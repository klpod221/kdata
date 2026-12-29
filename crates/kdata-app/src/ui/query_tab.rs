// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use chrono::Utc;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, Styled, Window,
};
use kdata_core::models::{QueryHistoryEntry, QueryResult, TableTarget};
use uuid::Uuid;
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::badge::Badge;
use klpod221_ui::ui::button::Button;
use klpod221_ui::ui::code_editor::CodeEditor;
use klpod221_ui::ui::data_table::{DataCell, DataColumn, DataTable};
use klpod221_ui::ui::size::ControlSize;
use klpod221_ui::ui::toast::ToastKind;
use tokio_util::sync::CancellationToken;

use crate::state::AppStoreHandle;

pub struct QueryTab {
    pub id: String,
    pub title: String,
    pub connection_id: String,
    pub database: String,
    editor: Entity<CodeEditor>,
    grid: Entity<DataTable>,
    running: bool,
    cancel_token: Option<CancellationToken>,
    last_elapsed_ms: Option<u64>,
    last_row_count: Option<usize>,
    messages: Vec<String>,
    show_messages: bool,
}

impl QueryTab {
    pub fn new(
        id: String,
        title: String,
        connection_id: String,
        database: String,
        initial_sql: String,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editor = cx.new(|cx| CodeEditor::new(&initial_sql, "query.sql", cx));
        let grid = cx.new(|cx| {
            DataTable::new(Vec::new(), Vec::new(), cx)
                .empty_text("Run a query with Ctrl+Enter to see results")
                .show_toolbar(true)
        });
        Self {
            id,
            title,
            connection_id,
            database,
            editor,
            grid,
            running: false,
            cancel_token: None,
            last_elapsed_ms: None,
            last_row_count: None,
            messages: Vec::new(),
            show_messages: false,
        }
    }

    pub fn for_table_query(
        id: String,
        connection_id: String,
        target: &TableTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let qualified = if target.schema.is_empty() || target.schema == "main" {
            format!("\"{}\"", target.table)
        } else {
            format!("\"{}\".\"{}\"", target.schema, target.table)
        };
        let sql = format!("SELECT * FROM {qualified} LIMIT 100;\n");
        Self::new(
            id,
            format!("Query: {}", target.table),
            connection_id,
            target.database.clone(),
            sql,
            window,
            cx,
        )
    }

    pub fn run_query(&mut self, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let sql = self.editor.read(cx).content();
        if sql.trim().is_empty() {
            return;
        }
        let store = AppStoreHandle::get(cx);
        let (driver_opt, conn_name, rt) = {
            let s = store.read(cx);
            let driver = s.active_drivers.get(&self.connection_id).cloned();
            let name = s
                .connections
                .iter()
                .find(|c| c.id == self.connection_id)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Unknown".to_string());
            (driver, name, s.rt.clone())
        };

        let Some(driver) = driver_opt else {
            store.update(cx, |s, cx| {
                s.push_toast(ToastKind::Warning, "Connect to a database first", cx);
            });
            return;
        };

        let cancel = CancellationToken::new();
        let cancel_exec = cancel.clone();
        self.running = true;
        self.cancel_token = Some(cancel);
        self.messages.clear();
        self.grid.update(cx, |g, cx| g.set_loading(true, cx));
        cx.notify();

        let cid = self.connection_id.clone();
        let db = self.database.clone();
        let sql_for_hist = sql.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { driver.execute_sql(&sql, cancel_exec).await })
                .await;

            let _ = this.update(cx, |tab, cx| {
                tab.running = false;
                tab.cancel_token = None;
                match res {
                    Ok(Ok(results)) => {
                        tab.apply_results(&results, cx);
                        let elapsed: u64 = results.iter().map(|r| r.elapsed_ms).sum();
                        let rows = results.last().map(|r| r.rows.len());
                        store.update(cx, |s, cx| {
                            s.record_history(
                                QueryHistoryEntry {
                                    id: Uuid::new_v4().to_string(),
                                    connection_id: cid,
                                    connection_name: conn_name,
                                    database: db,
                                    sql: sql_for_hist,
                                    elapsed_ms: elapsed,
                                    row_count: rows,
                                    error: None,
                                    executed_at_unix: Utc::now().timestamp(),
                                },
                                cx,
                            );
                        });
                    }
                    Ok(Err(err)) => {
                        let msg = err.to_string();
                        tab.messages = vec![msg.clone()];
                        tab.show_messages = true;
                        tab.grid.update(cx, |g, cx| g.set_loading(false, cx));
                        store.update(cx, |s, cx| {
                            s.record_history(
                                QueryHistoryEntry {
                                    id: Uuid::new_v4().to_string(),
                                    connection_id: cid,
                                    connection_name: conn_name,
                                    database: db,
                                    sql: sql_for_hist,
                                    elapsed_ms: 0,
                                    row_count: None,
                                    error: Some(msg.clone()),
                                    executed_at_unix: Utc::now().timestamp(),
                                },
                                cx,
                            );
                            s.push_toast(ToastKind::Error, msg, cx);
                        });
                    }
                    Err(join_err) => {
                        let msg = format!("Query task failed: {join_err}");
                        tab.messages = vec![msg.clone()];
                        tab.show_messages = true;
                        tab.grid.update(cx, |g, cx| g.set_loading(false, cx));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn cancel_query(&mut self, cx: &mut Context<Self>) {
        if let Some(tok) = &self.cancel_token {
            tok.cancel();
        }
        self.running = false;
        cx.notify();
    }

    fn apply_results(&mut self, results: &[QueryResult], cx: &mut Context<Self>) {
        let mut msgs = Vec::new();
        for r in results {
            msgs.extend(r.messages.clone());
            if let Some(aff) = r.affected_rows {
                msgs.push(format!("Completed in {} ms ({aff} row(s) affected)", r.elapsed_ms));
            } else {
                msgs.push(format!("Returned {} row(s) in {} ms", r.rows.len(), r.elapsed_ms));
            }
        }
        self.messages = msgs;

        if let Some(last) = results.iter().rev().find(|r| !r.columns.is_empty()).or(results.last()) {
            self.last_elapsed_ms = Some(last.elapsed_ms);
            self.last_row_count = Some(last.rows.len());
            if last.columns.is_empty() {
                self.show_messages = true;
                self.grid.update(cx, |g, cx| {
                    g.set_data(Vec::new(), Vec::new(), cx);
                    g.set_loading(false, cx);
                });
            } else {
                self.show_messages = false;
                let cols: Vec<DataColumn> = last
                    .columns
                    .iter()
                    .map(|col| {
                        let mut dc = DataColumn::new(col.name.clone(), col.name.clone());
                        if col.is_numeric {
                            dc = dc.align_right();
                        }
                        dc
                    })
                    .collect();
                let rows: Vec<Vec<DataCell>> = last
                    .rows
                    .iter()
                    .map(|row| {
                        row.iter()
                            .map(|cell| DataCell::from(cell.to_display_string()))
                            .collect()
                    })
                    .collect();
                self.grid.update(cx, |g, cx| {
                    g.set_data(cols, rows, cx);
                    g.set_loading(false, cx);
                });
            }
        } else {
            self.grid.update(cx, |g, cx| g.set_loading(false, cx));
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.control && event.keystroke.key == "enter" {
            self.run_query(cx);
        }
    }
}

impl Render for QueryTab {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::active(cx).colors;
        let running = self.running;
        let show_messages = self.show_messages;
        let elapsed = self.last_elapsed_ms;
        let row_count = self.last_row_count;

        let conn_label = AppStoreHandle::get(cx)
            .read(cx)
            .connections
            .iter()
            .find(|cfg| cfg.id == self.connection_id)
            .map(|cfg| cfg.name.clone())
            .unwrap_or_else(|| "Disconnected".to_string());

        let self_run = cx.entity().clone();
        let self_cancel = cx.entity().clone();
        let self_grid = cx.entity().clone();
        let self_msg = cx.entity().clone();

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .bg(c.bg_primary)
            .on_key_down(cx.listener(Self::on_key_down))
            // Toolbar
            .child(
                div()
                    .h(px(36.0))
                    .min_h(px(36.0))
                    .px_3()
                    .bg(c.bg_secondary)
                    .border_b_1()
                    .border_color(c.border_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(if running {
                                Button::new("query-cancel", "Cancel")
                                    .icon("square")
                                    .size(ControlSize::Sm)
                                    .danger()
                                    .on_click(move |_, cx| {
                                        self_cancel.update(cx, |this, cx| this.cancel_query(cx));
                                    })
                            } else {
                                Button::new("query-run", "Run (Ctrl+Enter)")
                                    .icon("play")
                                    .size(ControlSize::Sm)
                                    .primary()
                                    .on_click(move |_, cx| {
                                        self_run.update(cx, |this, cx| this.run_query(cx));
                                    })
                            })
                            .child(Badge::new(conn_label).xs()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when_some(row_count, |el, n| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(c.text_muted)
                                        .child(format!("{n} rows")),
                                )
                            })
                            .when_some(elapsed, |el, ms| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(c.text_muted)
                                        .child(format!("{ms} ms")),
                                )
                            })
                            .child(
                                Button::new("tab-res-grid", "Results")
                                    .size(ControlSize::Xs)
                                    .ghost()
                                    .active(!show_messages)
                                    .on_click(move |_, cx| {
                                        self_grid.update(cx, |this, cx| {
                                            this.show_messages = false;
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                Button::new("tab-res-msg", "Messages")
                                    .size(ControlSize::Xs)
                                    .ghost()
                                    .active(show_messages)
                                    .on_click(move |_, cx| {
                                        self_msg.update(cx, |this, cx| {
                                            this.show_messages = true;
                                            cx.notify();
                                        });
                                    }),
                            ),
                    ),
            )
            // CodeEditor (must be wrapped in flex-col flex-1 min-h-0)
            .child(
                div()
                    .h(px(240.0))
                    .min_h(px(140.0))
                    .w_full()
                    .flex()
                    .flex_col()
                    .border_b_1()
                    .border_color(c.border_subtle)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .child(self.editor.clone()),
                    ),
            )
            // Results / Messages pane
            .child(if show_messages {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .p_3()
                    .bg(c.bg_primary)
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .children(self.messages.iter().map(|m| {
                        div()
                            .text_xs()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(c.text_secondary)
                            .child(m.clone())
                    }))
            } else {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(self.grid.clone())
            })
    }
}
