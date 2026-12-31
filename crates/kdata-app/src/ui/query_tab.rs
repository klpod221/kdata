// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::sync::Arc;

use chrono::Utc;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window,
};
use kdata_core::complete::{complete_query, SuggestionKind};
use kdata_core::format::format_sql;
use kdata_core::models::{
    EngineKind, QueryHistoryEntry, QueryResult, SavedQuery, SchemaNode, TableTarget,
};
use kdata_core::params::{bind_sql_params, extract_sql_params};
use kdata_core::safety::{DangerWarning, inspect_sql_danger};
use kdata_core::transfer::{ExportFormat, export_query_result};
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::badge::Badge;
use klpod221_ui::ui::button::Button;
use klpod221_ui::ui::code_editor::{
    CodeEditor, CompletionItem, CompletionKind, CompletionProvider, CompletionResult,
};
use klpod221_ui::ui::data_table::{DataCell, DataColumn, DataTable, DataTableAction};
use klpod221_ui::ui::icon::icon;
use klpod221_ui::ui::kbd::Kbd;
use klpod221_ui::ui::modal::Modal;
use klpod221_ui::ui::resize_handle::ResizeHandle;
use klpod221_ui::ui::select::{select_field_sized, SelectOption};
use klpod221_ui::ui::size::ControlSize;
use klpod221_ui::ui::text_input::TextInput;
use klpod221_ui::ui::toast::ToastKind;
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::state::AppStoreHandle;
use crate::ui::cell_inspector::{InspectedCell, render_cell_inspector};

type PendingParams = (String, Vec<(String, Entity<TextInput>)>);

fn build_completion_provider(
    snapshot: Arc<Mutex<(EngineKind, Vec<SchemaNode>)>>,
) -> CompletionProvider {
    Arc::new(move |ctx| {
        let (engine, schema) = snapshot.lock().clone();
        let suggestions = complete_query(ctx.text, ctx.cursor_byte, engine, &schema);
        let items = suggestions
            .into_iter()
            .map(|s| {
                let kind = match s.kind {
                    SuggestionKind::Keyword | SuggestionKind::Operator => CompletionKind::Keyword,
                    SuggestionKind::Table => CompletionKind::Table,
                    SuggestionKind::View => CompletionKind::View,
                    SuggestionKind::Column => CompletionKind::Column,
                    SuggestionKind::Function => CompletionKind::Function,
                    SuggestionKind::Schema => CompletionKind::Schema,
                    SuggestionKind::Command => CompletionKind::Command,
                };
                let mut item = CompletionItem::new(s.label.clone(), kind)
                    .insert_text(s.insert_text)
                    .sort_text(format!("{:02}_{}", s.sort_priority, s.label));
                if let Some(detail) = s.detail {
                    item = item.detail(detail);
                }
                item
            })
            .collect();
        CompletionResult {
            items,
            incomplete: false,
        }
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResultPaneMode {
    Collapsed,
    Split,
    Maximized,
}

pub struct QueryTab {
    pub id: String,
    pub title: String,
    pub connection_id: String,
    pub database: String,
    editor: Entity<CodeEditor>,
    grid: Entity<DataTable>,
    all_results: Vec<QueryResult>,
    active_result_idx: usize,
    running: bool,
    cancel_token: Option<CancellationToken>,
    last_elapsed_ms: Option<u64>,
    last_row_count: Option<usize>,
    messages: Vec<String>,
    show_messages: bool,
    show_inspector: bool,
    result_mode: ResultPaneMode,
    result_height: f32,
    resizing_result: bool,
    drag_start_y: f32,
    drag_start_height: f32,
    schema_snapshot: Arc<Mutex<(EngineKind, Vec<SchemaNode>)>>,
    active_conn_id_shared: Arc<Mutex<String>>,
    inspected: Option<InspectedCell>,
    pending_danger: Option<(String, Vec<DangerWarning>)>,
    pending_params: Option<PendingParams>,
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
        let store = AppStoreHandle::get(cx);
        let initial_state = {
            let s = store.read(cx);
            let engine = s
                .connections
                .iter()
                .find(|c| c.id == connection_id)
                .map(|c| c.engine)
                .unwrap_or(EngineKind::Sqlite);
            let schema = s.schema_trees.get(&connection_id).cloned().unwrap_or_default();
            (engine, schema)
        };
        let schema_snapshot = Arc::new(Mutex::new(initial_state));
        let active_conn_id_shared = Arc::new(Mutex::new(connection_id.clone()));
        let obs_snapshot = schema_snapshot.clone();
        let obs_conn_id = active_conn_id_shared.clone();
        cx.observe(&store, move |_this, store, cx| {
            let cid = obs_conn_id.lock().clone();
            let s = store.read(cx);
            let engine = s
                .connections
                .iter()
                .find(|c| c.id == cid)
                .map(|c| c.engine)
                .unwrap_or(EngineKind::Sqlite);
            let schema = s.schema_trees.get(&cid).cloned().unwrap_or_default();
            *obs_snapshot.lock() = (engine, schema);
        })
        .detach();

        let editor = cx.new(|cx| {
            CodeEditor::new(&initial_sql, "query.sql", cx)
                .with_completion_triggers(vec!['.', '$'])
                .with_completion_provider(build_completion_provider(schema_snapshot.clone()))
        });
        let ent = cx.entity().clone();
        let grid = cx.new(|cx| {
            DataTable::new(Vec::new(), Vec::new(), cx)
                .empty_text("Run a query with Ctrl+Enter to see results")
                .show_toolbar(true)
                .with_on_action(move |action, _w, cx| {
                    if let DataTableAction::CellFocused { row, col } = action {
                        ent.update(cx, |tab, cx| tab.inspect_cell(row, col, cx));
                    }
                })
        });
        Self {
            id,
            title,
            connection_id,
            database,
            editor,
            grid,
            all_results: Vec::new(),
            active_result_idx: 0,
            running: false,
            cancel_token: None,
            last_elapsed_ms: None,
            last_row_count: None,
            messages: Vec::new(),
            show_messages: false,
            show_inspector: false,
            result_mode: ResultPaneMode::Collapsed,
            result_height: 300.0,
            resizing_result: false,
            drag_start_y: 0.0,
            drag_start_height: 300.0,
            schema_snapshot,
            active_conn_id_shared,
            inspected: None,
            pending_danger: None,
            pending_params: None,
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

    pub fn current_sql(&self, cx: &gpui::App) -> String {
        self.editor.read(cx).content()
    }

    fn inspect_cell(&mut self, row: usize, col: usize, cx: &mut Context<Self>) {
        if let Some(res) = self.all_results.get(self.active_result_idx)
            && let Some(meta) = res.columns.get(col)
        {
            let value = res
                .rows
                .get(row)
                .and_then(|r| r.get(col))
                .and_then(|v| v.to_display_string());
            self.inspected = Some(InspectedCell {
                column: meta.name.clone(),
                value,
                fk: None,
            });
            cx.notify();
        }
    }

    pub fn format_editor(&mut self, cx: &mut Context<Self>) {
        let sql = self.editor.read(cx).content();
        let formatted = format_sql(&sql);
        if !formatted.is_empty() {
            self.editor.update(cx, |ed, cx| ed.reset_content(&formatted, cx));
        }
    }

    pub fn save_snippet(&mut self, cx: &mut Context<Self>) {
        let sql = self.editor.read(cx).content();
        if sql.trim().is_empty() {
            return;
        }
        let q = SavedQuery {
            id: self.id.clone(),
            name: self.title.clone(),
            connection_id: self.connection_id.clone(),
            database: self.database.clone(),
            sql,
            updated_at_unix: Utc::now().timestamp(),
        };
        AppStoreHandle::get(cx).update(cx, |s, cx| s.save_query(q, cx));
    }

    pub fn export_active_result(&mut self, cx: &mut Context<Self>) {
        let Some(result) = self.all_results.get(self.active_result_idx).cloned() else {
            AppStoreHandle::get(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Warning, "No query result to export", cx);
            });
            return;
        };
        let store = AppStoreHandle::get(cx);
        let engine = store
            .read(cx)
            .connections
            .iter()
            .find(|c| c.id == self.connection_id)
            .map(|c| c.engine)
            .unwrap_or(EngineKind::Postgres);
        let rt = store.read(cx).rt.clone();
        let title = self.title.clone();

        cx.spawn(async move |_this, cx| {
            let picked = rt
                .spawn(async move {
                    tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .set_file_name("result.csv")
                            .add_filter("CSV / JSON / NDJSON / SQL / Markdown", &["csv", "json", "ndjson", "sql", "md"])
                            .save_file()
                    })
                    .await
                    .ok()
                    .flatten()
                })
                .await
                .ok()
                .flatten();

            if let Some(path) = picked {
                let fmt = ExportFormat::from_path(&path);
                let res = export_query_result(&path, fmt, &title, engine, &result);
                store.update(cx, |s, cx| match res {
                    Ok(n) => s.push_toast(
                        ToastKind::Success,
                        format!("Exported {n} row(s) to {}", path.display()),
                        cx,
                    ),
                    Err(e) => s.push_toast(ToastKind::Error, format!("Export failed: {e}"), cx),
                });
            }
        })
        .detach();
    }

    pub fn open_sql_file(&mut self, cx: &mut Context<Self>) {
        let rt = AppStoreHandle::get(cx).read(cx).rt.clone();
        cx.spawn(async move |this, cx| {
            let picked = rt
                .spawn(async move {
                    tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .add_filter("SQL Script", &["sql", "txt"])
                            .pick_file()
                    })
                    .await
                    .ok()
                    .flatten()
                })
                .await
                .ok()
                .flatten();

            if let Some(path) = picked
                && let Ok(content) = std::fs::read_to_string(&path)
            {
                let _ = this.update(cx, |tab, cx| {
                    tab.editor.update(cx, |ed, cx| ed.reset_content(&content, cx));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn run_query(&mut self, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let sql = self.editor.read(cx).content();
        if sql.trim().is_empty() {
            return;
        }
        let engine = AppStoreHandle::get(cx)
            .read(cx)
            .connections
            .iter()
            .find(|c| c.id == self.connection_id)
            .map(|c| c.engine)
            .unwrap_or(EngineKind::Postgres);

        if matches!(
            engine,
            EngineKind::Sqlite | EngineKind::Postgres | EngineKind::Mysql | EngineKind::Mssql
        ) {
            let params = extract_sql_params(&sql);
            if !params.is_empty() {
                let inputs: Vec<(String, Entity<TextInput>)> = params
                    .into_iter()
                    .map(|name| {
                        let ph = format!("Value for :{name}");
                        let input = cx.new(|cx| TextInput::new(ph, cx).size(ControlSize::Sm));
                        (name, input)
                    })
                    .collect();
                self.pending_params = Some((sql, inputs));
                cx.notify();
                return;
            }
        }
        self.check_danger_and_run(sql, cx);
    }

    fn check_danger_and_run(&mut self, sql: String, cx: &mut Context<Self>) {
        let warnings = inspect_sql_danger(&sql);
        if !warnings.is_empty() {
            self.pending_danger = Some((sql, warnings));
            cx.notify();
            return;
        }
        self.execute_confirmed_sql(sql, cx);
    }

    fn execute_confirmed_sql(&mut self, sql: String, cx: &mut Context<Self>) {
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
                        tab.apply_results(results, cx);
                        let elapsed: u64 = tab.all_results.iter().map(|r| r.elapsed_ms).sum();
                        let rows = tab.all_results.last().map(|r| r.rows.len());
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
                        if tab.result_mode == ResultPaneMode::Collapsed {
                            tab.result_mode = ResultPaneMode::Split;
                        }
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
                        if tab.result_mode == ResultPaneMode::Collapsed {
                            tab.result_mode = ResultPaneMode::Split;
                        }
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

    fn show_result_at(&mut self, idx: usize, cx: &mut Context<Self>) {
        self.active_result_idx = idx;
        let Some(res) = self.all_results.get(idx) else {
            return;
        };
        self.last_elapsed_ms = Some(res.elapsed_ms);
        self.last_row_count = Some(res.rows.len());
        if res.columns.is_empty() {
            self.show_messages = true;
            self.grid.update(cx, |g, cx| {
                g.set_data(Vec::new(), Vec::new(), cx);
                g.set_loading(false, cx);
            });
        } else {
            self.show_messages = false;
            let cols: Vec<DataColumn> = res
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
            let rows: Vec<Vec<DataCell>> = res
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
        cx.notify();
    }

    fn apply_results(&mut self, results: Vec<QueryResult>, cx: &mut Context<Self>) {
        let mut msgs = Vec::new();
        for r in &results {
            msgs.extend(r.messages.clone());
            if let Some(aff) = r.affected_rows {
                msgs.push(format!("Completed in {} ms ({aff} row(s) affected)", r.elapsed_ms));
            } else {
                msgs.push(format!("Returned {} row(s) in {} ms", r.rows.len(), r.elapsed_ms));
            }
        }
        self.messages = msgs;
        self.all_results = results;
        if self.result_mode == ResultPaneMode::Collapsed {
            self.result_mode = ResultPaneMode::Split;
        }

        if let Some(idx) = self
            .all_results
            .iter()
            .rposition(|r| !r.columns.is_empty())
            .or_else(|| (!self.all_results.is_empty()).then_some(self.all_results.len() - 1))
        {
            self.show_result_at(idx, cx);
        } else {
            self.grid.update(cx, |g, cx| g.set_loading(false, cx));
        }
    }

    fn set_connection(&mut self, conn_id: String, cx: &mut Context<Self>) {
        self.connection_id = conn_id.clone();
        *self.active_conn_id_shared.lock() = conn_id.clone();
        let store = AppStoreHandle::get(cx);
        let (engine, schema, is_connected) = {
            let s = store.read(cx);
            let engine = s
                .connections
                .iter()
                .find(|c| c.id == conn_id)
                .map(|c| c.engine)
                .unwrap_or(EngineKind::Sqlite);
            let schema = s.schema_trees.get(&conn_id).cloned().unwrap_or_default();
            let connected = s.active_drivers.contains_key(&conn_id);
            (engine, schema, connected)
        };
        *self.schema_snapshot.lock() = (engine, schema);
        if !conn_id.is_empty() && !is_connected {
            store.update(cx, |s, cx| s.connect_connection(conn_id, cx));
        }
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.control {
            match event.keystroke.key.as_str() {
                "enter" => {
                    self.run_query(cx);
                    cx.stop_propagation();
                }
                "j" => {
                    self.result_mode = match self.result_mode {
                        ResultPaneMode::Collapsed => ResultPaneMode::Split,
                        ResultPaneMode::Split | ResultPaneMode::Maximized => {
                            ResultPaneMode::Collapsed
                        }
                    };
                    cx.notify();
                    cx.stop_propagation();
                }
                _ => {}
            }
        }
    }

    fn on_mouse_move(
        &mut self,
        ev: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.resizing_result {
            let cur_y: f32 = ev.position.y.into();
            let delta = self.drag_start_y - cur_y;
            self.result_height = (self.drag_start_height + delta).clamp(120.0, 680.0);
            cx.notify();
        }
    }

    fn on_mouse_up(&mut self, _ev: &MouseUpEvent, _window: &mut Window, _cx: &mut Context<Self>) {
        self.resizing_result = false;
    }
}

impl Render for QueryTab {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::active(cx).colors;
        let running = self.running;
        let show_messages = self.show_messages;
        let show_inspector = self.show_inspector;
        let elapsed = self.last_elapsed_ms;
        let row_count = self.last_row_count;
        let result_count = self.all_results.len();
        let active_idx = self.active_result_idx;

        let result_mode = self.result_mode;
        let result_height = self.result_height;
        let resizing_result = self.resizing_result;
        let msg_count = self.messages.len();
        let has_results = !self.all_results.is_empty();

        let (conn_options, selected_conn, env_badge, read_only) = {
            let s = AppStoreHandle::get(cx).read(cx);
            let opts: Vec<SelectOption> = s
                .connections
                .iter()
                .map(|cfg| {
                    let connected = s.active_drivers.contains_key(&cfg.id);
                    let suffix = if connected { "" } else { " (offline)" };
                    SelectOption::new(
                        cfg.id.clone(),
                        format!("[{}] {}{suffix}", cfg.engine.short_badge(), cfg.name),
                    )
                })
                .collect();
            let sel = (!self.connection_id.is_empty()).then(|| self.connection_id.clone());
            let (env_b, ro) = s
                .connections
                .iter()
                .find(|cfg| cfg.id == self.connection_id)
                .map(|cfg| (cfg.env_tag.short_label(), cfg.read_only))
                .unwrap_or(("", false));
            (opts, sel, env_b, ro)
        };

        let self_conn = cx.entity().clone();
        let self_run = cx.entity().clone();
        let self_cancel = cx.entity().clone();
        let self_fmt = cx.entity().clone();
        let self_save = cx.entity().clone();
        let self_open = cx.entity().clone();
        let self_exp = cx.entity().clone();
        let self_grid = cx.entity().clone();
        let self_msg = cx.entity().clone();
        let self_insp = cx.entity().clone();
        let self_insp_close = cx.entity().clone();
        let self_max = cx.entity().clone();
        let self_toggle = cx.entity().clone();
        let self_danger_cancel = cx.entity().clone();
        let self_danger_run = cx.entity().clone();
        let self_param_cancel = cx.entity().clone();
        let self_param_run = cx.entity().clone();

        let param_modal = self.pending_params.clone().map(|(sql, inputs)| {
            let body = div()
                .p_5()
                .flex()
                .flex_col()
                .gap_3()
                .children(inputs.iter().map(|(name, input)| {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c.text_secondary)
                                .child(format!(":{name}")),
                        )
                        .child(input.clone())
                }));
            let inputs_exec = inputs.clone();
            let footer = div()
                .w_full()
                .flex()
                .items_center()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("param-cancel", "Cancel")
                        .size(ControlSize::Sm)
                        .ghost()
                        .on_click(move |_, cx| {
                            self_param_cancel.update(cx, |t, cx| {
                                t.pending_params = None;
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::new("param-run", "Run Query")
                        .size(ControlSize::Sm)
                        .primary()
                        .on_click(move |_, cx| {
                            let mut map = HashMap::new();
                            for (name, input) in &inputs_exec {
                                map.insert(name.clone(), input.read(cx).value().to_string());
                            }
                            let bound = bind_sql_params(&sql, &map);
                            self_param_run.update(cx, |t, cx| {
                                t.pending_params = None;
                                t.check_danger_and_run(bound, cx);
                            });
                        }),
                );
            Modal::new("Query Parameters", px(420.0), px(420.0), body)
                .icon("code")
                .footer(footer)
        });

        let danger_modal = self.pending_danger.clone().map(|(sql, warnings)| {
            let body = div()
                .p_5()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(c.text_secondary)
                        .child("The following potentially destructive operation(s) were detected:"),
                )
                .children(warnings.into_iter().map(|w| {
                    div()
                        .px_2p5()
                        .py_1p5()
                        .rounded_md()
                        .bg(c.btn_danger_bg)
                        .border_1()
                        .border_color(c.btn_danger_border)
                        .text_xs()
                        .text_color(c.btn_danger_text)
                        .child(w.reason)
                }));
            let sql_exec = sql.clone();
            let footer = div()
                .w_full()
                .flex()
                .items_center()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("danger-cancel", "Cancel")
                        .size(ControlSize::Sm)
                        .ghost()
                        .on_click(move |_, cx| {
                            self_danger_cancel.update(cx, |t, cx| {
                                t.pending_danger = None;
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::new("danger-run", "Run Anyway")
                        .size(ControlSize::Sm)
                        .danger()
                        .on_click(move |_, cx| {
                            self_danger_run.update(cx, |t, cx| {
                                t.pending_danger = None;
                                t.execute_confirmed_sql(sql_exec.clone(), cx);
                            });
                        }),
                );
            Modal::new("Confirm Destructive Query", px(460.0), px(360.0), body)
                .icon("triangle-alert")
                .footer(footer)
        });

        let self_res_tabs = cx.entity().clone();

        let editor_toolbar = div()
            .h(px(36.0))
            .min_h(px(36.0))
            .px_3()
            .bg(c.bg_secondary)
            .border_b_1()
            .border_color(c.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .min_w_0()
                    .child(if running {
                        Button::new("query-cancel", "Cancel")
                            .icon("square")
                            .size(ControlSize::Sm)
                            .danger()
                            .on_click(move |_, cx| {
                                self_cancel.update(cx, |this, cx| this.cancel_query(cx));
                            })
                    } else {
                        Button::new("query-run", "Run")
                            .icon("play")
                            .size(ControlSize::Sm)
                            .primary()
                            .on_click(move |_, cx| {
                                self_run.update(cx, |this, cx| this.run_query(cx));
                            })
                    })
                    .child(
                        div().w(px(210.0)).flex_shrink_0().child(select_field_sized(
                            "query-conn-select",
                            conn_options,
                            selected_conn,
                            "Select connection...",
                            Some("database"),
                            ControlSize::Sm,
                            move |cid, _w, cx| {
                                self_conn.update(cx, |tab, cx| tab.set_connection(cid, cx));
                            },
                        )),
                    )
                    .child(
                        Button::new("query-fmt", "Format")
                            .icon("type")
                            .size(ControlSize::Xs)
                            .ghost()
                            .on_click(move |_, cx| {
                                self_fmt.update(cx, |t, cx| t.format_editor(cx));
                            }),
                    )
                    .child(
                        Button::new("query-save", "Save")
                            .icon("save")
                            .size(ControlSize::Xs)
                            .ghost()
                            .on_click(move |_, cx| {
                                self_save.update(cx, |t, cx| t.save_snippet(cx));
                            }),
                    )
                    .child(
                        Button::new("query-open-sql", "Open .sql")
                            .icon("folder-open")
                            .size(ControlSize::Xs)
                            .ghost()
                            .on_click(move |_, cx| {
                                self_open.update(cx, |t, cx| t.open_sql_file(cx));
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .when(!env_badge.is_empty(), |el| el.child(Badge::new(env_badge).xs()))
                    .when(read_only, |el| el.child(Badge::new("RO").xs()))
                    .child(Kbd::new("Ctrl+Enter")),
            );

        let result_header = div()
            .h(px(32.0))
            .min_h(px(32.0))
            .px_2()
            .bg(c.bg_secondary)
            .border_t_1()
            .when(result_mode != ResultPaneMode::Collapsed, |el| {
                el.border_b_1()
            })
            .border_color(c.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .when(result_count <= 1, |el| {
                        let self_g = self_grid.clone();
                        el.child(
                            Button::new("tab-res-grid", "Results")
                                .icon("layout-grid")
                                .size(ControlSize::Xs)
                                .ghost()
                                .active(!show_messages && result_mode != ResultPaneMode::Collapsed)
                                .on_click(move |_, cx| {
                                    self_g.update(cx, |this, cx| {
                                        this.show_messages = false;
                                        if this.result_mode == ResultPaneMode::Collapsed {
                                            this.result_mode = ResultPaneMode::Split;
                                        }
                                        cx.notify();
                                    });
                                }),
                        )
                    })
                    .when(result_count > 1, |el| {
                        el.children((0..result_count).map(|i| {
                            let ent = self_res_tabs.clone();
                            Button::new(
                                SharedString::from(format!("res-set-{i}")),
                                format!("Result {}", i + 1),
                            )
                            .size(ControlSize::Xs)
                            .ghost()
                            .active(
                                !show_messages
                                    && active_idx == i
                                    && result_mode != ResultPaneMode::Collapsed,
                            )
                            .on_click(move |_, cx| {
                                ent.update(cx, |t, cx| {
                                    if t.result_mode == ResultPaneMode::Collapsed {
                                        t.result_mode = ResultPaneMode::Split;
                                    }
                                    t.show_result_at(i, cx);
                                });
                            })
                        }))
                    })
                    .child(
                        Button::new(
                            "tab-res-msg",
                            if msg_count > 0 {
                                format!("Output ({msg_count})")
                            } else {
                                "Output".to_string()
                            },
                        )
                        .icon("terminal")
                        .size(ControlSize::Xs)
                        .ghost()
                        .active(show_messages && result_mode != ResultPaneMode::Collapsed)
                        .on_click(move |_, cx| {
                            self_msg.update(cx, |this, cx| {
                                this.show_messages = true;
                                if this.result_mode == ResultPaneMode::Collapsed {
                                    this.result_mode = ResultPaneMode::Split;
                                }
                                cx.notify();
                            });
                        }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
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
                                .text_color(c.text_dim)
                                .child(format!("{ms} ms")),
                        )
                    })
                    .when(has_results, |el| {
                        el.child(
                            Button::new("query-export", "Export")
                                .icon("download")
                                .size(ControlSize::Xs)
                                .ghost()
                                .on_click(move |_, cx| {
                                    self_exp.update(cx, |t, cx| t.export_active_result(cx));
                                }),
                        )
                    })
                    .when(result_mode != ResultPaneMode::Collapsed, |el| {
                        el.child(
                            Button::icon_only("tab-q-insp", "panel-right-open")
                                .size(ControlSize::Xs)
                                .active(show_inspector)
                                .on_click(move |_, cx| {
                                    self_insp.update(cx, |this, cx| {
                                        this.show_inspector = !this.show_inspector;
                                        cx.notify();
                                    });
                                }),
                        )
                    })
                    .child(
                        Button::icon_only(
                            "tab-q-max",
                            if result_mode == ResultPaneMode::Maximized {
                                "square-split-horizontal"
                            } else {
                                "maximize-2"
                            },
                        )
                        .size(ControlSize::Xs)
                        .on_click(move |_, cx| {
                            self_max.update(cx, |this, cx| {
                                this.result_mode = match this.result_mode {
                                    ResultPaneMode::Maximized => ResultPaneMode::Split,
                                    ResultPaneMode::Collapsed | ResultPaneMode::Split => {
                                        ResultPaneMode::Maximized
                                    }
                                };
                                cx.notify();
                            });
                        }),
                    )
                    .child(
                        Button::icon_only(
                            "tab-q-toggle-res",
                            if result_mode == ResultPaneMode::Collapsed {
                                "chevron-up"
                            } else {
                                "chevron-down"
                            },
                        )
                        .size(ControlSize::Xs)
                        .on_click(move |_, cx| {
                            self_toggle.update(cx, |this, cx| {
                                this.result_mode = match this.result_mode {
                                    ResultPaneMode::Collapsed => ResultPaneMode::Split,
                                    ResultPaneMode::Split | ResultPaneMode::Maximized => {
                                        ResultPaneMode::Collapsed
                                    }
                                };
                                cx.notify();
                            });
                        }),
                    ),
            );

        let result_body = if show_messages {
            if self.messages.is_empty() {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .bg(c.bg_primary)
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .child(icon("terminal", 24.0, c.text_dim))
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_muted)
                            .child("No output messages yet"),
                    )
                    .into_any_element()
            } else {
                div()
                    .id("query-output-scroll")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .p_3()
                    .bg(c.bg_primary)
                    .font_family("FiraCode Nerd Font")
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
                    .into_any_element()
            }
        } else if !has_results {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .bg(c.bg_primary)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .child(icon("layout-grid", 26.0, c.text_dim))
                .child(
                    div()
                        .text_xs()
                        .text_color(c.text_muted)
                        .child("Run a query with Ctrl+Enter to view results"),
                )
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .child(self.grid.clone())
                .into_any_element()
        };

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .bg(c.bg_primary)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .child(editor_toolbar)
            .when(result_mode != ResultPaneMode::Maximized, |el| {
                el.child(
                    div()
                        .flex_1()
                        .min_h(px(100.0))
                        .w_full()
                        .flex()
                        .flex_col()
                        .child(self.editor.clone()),
                )
            })
            .when(result_mode == ResultPaneMode::Split, |el| {
                el.child(
                    ResizeHandle::horizontal("query-result-resize")
                        .active(resizing_result)
                        .on_mouse_down(cx.listener(|this, ev: &MouseDownEvent, _, _| {
                            this.resizing_result = true;
                            this.drag_start_y = ev.position.y.into();
                            this.drag_start_height = this.result_height;
                        })),
                )
            })
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .when(result_mode == ResultPaneMode::Collapsed, |el| {
                        el.h(px(32.0))
                    })
                    .when(result_mode == ResultPaneMode::Split, |el| {
                        el.h(px(result_height)).min_h(px(120.0))
                    })
                    .when(result_mode == ResultPaneMode::Maximized, |el| {
                        el.flex_1().min_h_0()
                    })
                    .child(result_header)
                    .when(result_mode != ResultPaneMode::Collapsed, |el| {
                        el.child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .w_full()
                                .flex()
                                .child(result_body)
                                .when(show_inspector, |el| {
                                    let cell = self.inspected.clone().unwrap_or(InspectedCell {
                                        column: "None".to_string(),
                                        value: None,
                                        fk: None,
                                    });
                                    el.child(render_cell_inspector(
                                        &cell,
                                        move |_, cx| {
                                            self_insp_close.update(cx, |this, cx| {
                                                this.show_inspector = false;
                                                cx.notify();
                                            });
                                        },
                                        None,
                                        cx,
                                    ))
                                }),
                        )
                    }),
            )
            .when_some(param_modal, |el, m| el.child(m))
            .when_some(danger_modal, |el, m| el.child(m))
    }
}
