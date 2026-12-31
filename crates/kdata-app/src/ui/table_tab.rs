// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, App, AppContext, ClipboardItem, Context, Entity, FontWeight, IntoElement,
    ParentElement, Render, Styled, Window,
};
use kdata_core::models::{
    CellValue, EngineKind, QueryResult, RowMutation, TableMetadata, TablePageQuery, TableTarget,
    generate_mutation_sql, sql_literal,
};
use kdata_core::transfer::{
    ExportFormat, export_query_result, import_csv_to_mutations, import_json_to_mutations,
};
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::badge::Badge;
use klpod221_ui::ui::button::Button;
use klpod221_ui::ui::data_table::{
    CellEdit, DataCell, DataColumn, DataTable, DataTableAction, SortDirection, TableQuery,
};
use klpod221_ui::ui::modal::Modal;
use klpod221_ui::ui::size::ControlSize;
use klpod221_ui::ui::toast::ToastKind;

use crate::state::AppStoreHandle;
use crate::ui::cell_inspector::{FkJumpHandler, InspectedCell, render_cell_inspector};

type OpenSqlCb = Rc<dyn Fn(String, TableTarget, &mut Window, &mut App) + 'static>;
type JumpFkCb = Rc<dyn Fn(String, TableTarget, String, &mut Window, &mut App) + 'static>;

pub struct TableTabCallbacks {
    pub on_open_sql: OpenSqlCb,
    pub on_jump_fk: JumpFkCb,
}

pub struct TableTab {
    pub id: String,
    pub title: String,
    pub connection_id: String,
    pub target: TableTarget,
    engine: EngineKind,
    read_only: bool,
    grid: Entity<DataTable>,
    columns: Vec<String>,
    last_result: Option<QueryResult>,
    current_rows: Vec<Vec<CellValue>>,
    meta: TableMetadata,
    page_size: usize,
    last_elapsed_ms: Option<u64>,
    staged: Vec<RowMutation>,
    show_preview_sql: bool,
    ddl_text: Option<String>,
    show_inspector: bool,
    focused_cell: Option<(usize, usize)>,
    on_open_sql: OpenSqlCb,
    on_jump_fk: JumpFkCb,
}

impl TableTab {
    pub fn new(
        id: String,
        connection_id: String,
        target: TableTarget,
        initial_filter: Option<String>,
        page_size: usize,
        callbacks: TableTabCallbacks,
        cx: &mut Context<Self>,
    ) -> Self {
        let (engine, read_only) = AppStoreHandle::get(cx)
            .read(cx)
            .connections
            .iter()
            .find(|c| c.id == connection_id)
            .map(|c| (c.engine, c.read_only))
            .unwrap_or((EngineKind::Sqlite, false));

        let ent = cx.entity().clone();
        let grid = cx.new(|cx| {
            DataTable::new(Vec::new(), Vec::new(), cx)
                .table_name(target.table.clone())
                .lazy_mode(true)
                .editable(!read_only)
                .page_size(page_size)
                .empty_text("No rows in table")
                .with_on_action(move |action, _window, cx| {
                    ent.update(cx, |tab, cx| match action {
                        DataTableAction::QueryChanged(q) => tab.load_page(q, cx),
                        DataTableAction::CellFocused { row, col } => {
                            tab.focused_cell = Some((row, col));
                            cx.notify();
                        }
                        DataTableAction::CommitEdits(edits) => tab.stage_edits(edits, cx),
                        DataTableAction::RowDoubleClicked(_) | DataTableAction::SortChanged(_) => {}
                    });
                })
        });

        let mut tab = Self {
            id,
            title: target.display_name(),
            connection_id,
            target,
            engine,
            read_only,
            grid,
            columns: Vec::new(),
            last_result: None,
            current_rows: Vec::new(),
            meta: TableMetadata::default(),
            page_size,
            last_elapsed_ms: None,
            staged: Vec::new(),
            show_preview_sql: false,
            ddl_text: None,
            show_inspector: false,
            focused_cell: None,
            on_open_sql: callbacks.on_open_sql,
            on_jump_fk: callbacks.on_jump_fk,
        };
        tab.load_metadata(cx);
        let mut q = tab.grid.read(cx).query(cx);
        if let Some(f) = initial_filter {
            q.filter = f;
        }
        tab.load_page(q, cx);
        tab
    }

    fn load_metadata(&mut self, cx: &mut Context<Self>) {
        let store = AppStoreHandle::get(cx);
        let (driver_opt, rt) = {
            let s = store.read(cx);
            (s.active_drivers.get(&self.connection_id).cloned(), s.rt.clone())
        };
        let Some(driver) = driver_opt else {
            return;
        };
        let target = self.target.clone();
        cx.spawn(async move |this, cx| {
            let res = rt.spawn(async move { driver.table_metadata(&target).await }).await;
            if let Ok(Ok(meta)) = res {
                let _ = this.update(cx, |tab, cx| {
                    tab.meta = meta;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn pk_values_for_row(&self, row_idx: usize) -> Option<Vec<(String, CellValue)>> {
        if self.meta.primary_keys.is_empty() {
            return None;
        }
        let row = self.current_rows.get(row_idx)?;
        let mut pks = Vec::new();
        for pk_col in &self.meta.primary_keys {
            let col_idx = self.columns.iter().position(|c| c == pk_col)?;
            let val = row.get(col_idx)?.clone();
            pks.push((pk_col.clone(), val));
        }
        Some(pks)
    }

    fn stage_edits(&mut self, edits: Vec<CellEdit>, cx: &mut Context<Self>) {
        if self.read_only {
            AppStoreHandle::get(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Warning, "Connection is Read-Only", cx);
            });
            return;
        }
        if self.meta.primary_keys.is_empty() {
            AppStoreHandle::get(cx).update(cx, |s, cx| {
                s.push_toast(
                    ToastKind::Warning,
                    "Table has no primary key; inline editing requires a primary key",
                    cx,
                );
            });
            return;
        }
        for edit in edits {
            let Some(pk_values) = self.pk_values_for_row(edit.row) else {
                continue;
            };
            let Some(col_name) = self.columns.get(edit.col).cloned() else {
                continue;
            };
            let new_val = match edit.new_value {
                DataCell::Null => CellValue::Null,
                DataCell::Text(s) => CellValue::Text(s),
            };
            self.staged.push(RowMutation::Update {
                pk_values,
                changes: vec![(col_name, new_val)],
            });
        }
        cx.notify();
    }

    fn stage_delete_focused(&mut self, cx: &mut Context<Self>) {
        let Some((row_idx, _)) = self.focused_cell else {
            return;
        };
        let Some(pk_values) = self.pk_values_for_row(row_idx) else {
            AppStoreHandle::get(cx).update(cx, |s, cx| {
                s.push_toast(
                    ToastKind::Warning,
                    "Select a row in a table with a primary key to delete",
                    cx,
                );
            });
            return;
        };
        self.staged.push(RowMutation::Delete { pk_values });
        cx.notify();
    }

    fn commit_staged(&mut self, cx: &mut Context<Self>) {
        if self.staged.is_empty() {
            return;
        }
        let store = AppStoreHandle::get(cx);
        let (driver_opt, rt) = {
            let s = store.read(cx);
            (s.active_drivers.get(&self.connection_id).cloned(), s.rt.clone())
        };
        let Some(driver) = driver_opt else {
            return;
        };
        let target = self.target.clone();
        let mutations = self.staged.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { driver.apply_mutations(&target, &mutations).await })
                .await;
            let _ = this.update(cx, |tab, cx| {
                match res {
                    Ok(Ok(n)) => {
                        tab.staged.clear();
                        tab.show_preview_sql = false;
                        tab.reload(cx);
                        store.update(cx, |s, cx| {
                            s.push_toast(
                                ToastKind::Success,
                                format!("Committed {n} row change(s)"),
                                cx,
                            );
                        });
                    }
                    Ok(Err(e)) => {
                        store.update(cx, |s, cx| s.push_toast(ToastKind::Error, e.to_string(), cx));
                    }
                    Err(e) => {
                        store.update(cx, |s, cx| s.push_toast(ToastKind::Error, format!("{e}"), cx));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let q = self.grid.read(cx).query(cx);
        self.load_page(q, cx);
    }

    fn open_ddl(&mut self, cx: &mut Context<Self>) {
        let store = AppStoreHandle::get(cx);
        let (driver_opt, rt) = {
            let s = store.read(cx);
            (s.active_drivers.get(&self.connection_id).cloned(), s.rt.clone())
        };
        let Some(driver) = driver_opt else {
            return;
        };
        let target = self.target.clone();
        cx.spawn(async move |this, cx| {
            let res = rt.spawn(async move { driver.table_ddl(&target).await }).await;
            let _ = this.update(cx, |tab, cx| {
                match res {
                    Ok(Ok(ddl)) => tab.ddl_text = Some(ddl),
                    Ok(Err(e)) => {
                        store.update(cx, |s, cx| s.push_toast(ToastKind::Error, e.to_string(), cx));
                    }
                    Err(e) => {
                        store.update(cx, |s, cx| s.push_toast(ToastKind::Error, format!("{e}"), cx));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn export_current(&mut self, cx: &mut Context<Self>) {
        let Some(result) = self.last_result.clone() else {
            return;
        };
        let store = AppStoreHandle::get(cx);
        let rt = store.read(cx).rt.clone();
        let engine = self.engine;
        let table = self.target.table.clone();
        let default_name = format!("{table}.csv");

        cx.spawn(async move |_this, cx| {
            let picked = rt
                .spawn(async move {
                    tokio::task::spawn_blocking(move || {
                        rfd::FileDialog::new()
                            .set_file_name(&default_name)
                            .add_filter(
                                "CSV / JSON / NDJSON / SQL / Markdown",
                                &["csv", "json", "ndjson", "sql", "md"],
                            )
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
                let res = export_query_result(&path, fmt, &table, engine, &result);
                store.update(cx, |s, cx| match res {
                    Ok(n) => s.push_toast(
                        ToastKind::Success,
                        format!("Exported {n} row(s)"),
                        cx,
                    ),
                    Err(e) => s.push_toast(ToastKind::Error, format!("Export failed: {e}"), cx),
                });
            }
        })
        .detach();
    }

    fn import_file(&mut self, cx: &mut Context<Self>) {
        if self.read_only {
            AppStoreHandle::get(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Warning, "Connection is Read-Only", cx);
            });
            return;
        }
        let store = AppStoreHandle::get(cx);
        let (driver_opt, rt) = {
            let s = store.read(cx);
            (s.active_drivers.get(&self.connection_id).cloned(), s.rt.clone())
        };
        let Some(driver) = driver_opt else {
            return;
        };
        let target = self.target.clone();

        cx.spawn(async move |this, cx| {
            let picked = rt
                .spawn(async move {
                    tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .add_filter("CSV / JSON", &["csv", "json"])
                            .pick_file()
                    })
                    .await
                    .ok()
                    .flatten()
                })
                .await
                .ok()
                .flatten();

            if let Some(path) = picked {
                let is_json = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.eq_ignore_ascii_case("json"));
                let muts_res = if is_json {
                    import_json_to_mutations(&path)
                } else {
                    import_csv_to_mutations(&path)
                };
                match muts_res {
                    Ok(muts) => {
                        let exec = rt
                            .spawn(async move { driver.apply_mutations(&target, &muts).await })
                            .await;
                        let _ = this.update(cx, |tab, cx| match exec {
                            Ok(Ok(n)) => {
                                tab.reload(cx);
                                store.update(cx, |s, cx| {
                                    s.push_toast(
                                        ToastKind::Success,
                                        format!("Imported {n} row(s)"),
                                        cx,
                                    );
                                });
                            }
                            Ok(Err(e)) => {
                                store.update(cx, |s, cx| {
                                    s.push_toast(ToastKind::Error, e.to_string(), cx);
                                });
                            }
                            Err(e) => {
                                store.update(cx, |s, cx| {
                                    s.push_toast(ToastKind::Error, format!("{e}"), cx);
                                });
                            }
                        });
                    }
                    Err(e) => {
                        store.update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Import failed: {e}"), cx);
                        });
                    }
                }
            }
        })
        .detach();
    }

    fn load_page(&mut self, q: TableQuery, cx: &mut Context<Self>) {
        let store = AppStoreHandle::get(cx);
        let (driver_opt, rt) = {
            let s = store.read(cx);
            (s.active_drivers.get(&self.connection_id).cloned(), s.rt.clone())
        };
        let Some(driver) = driver_opt else {
            return;
        };

        let sort_col = q.sort.and_then(|s| self.columns.get(s.column).cloned());
        let sort_asc = q
            .sort
            .map(|s| s.direction == SortDirection::Asc)
            .unwrap_or(true);
        let req = TablePageQuery {
            filter: q.filter,
            sort_col,
            sort_asc,
            page: q.page.max(1),
            page_size: q.page_size.max(self.page_size.min(1)),
        };
        let target = self.target.clone();
        self.grid.update(cx, |g, cx| g.set_loading(true, cx));

        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { driver.fetch_table_page(&target, &req).await })
                .await;

            let _ = this.update(cx, |tab, cx| {
                match res {
                    Ok(Ok(result)) => {
                        tab.last_elapsed_ms = Some(result.elapsed_ms);
                        let total = result.total_rows.unwrap_or(result.rows.len());
                        tab.current_rows = result.rows.clone();
                        tab.last_result = Some(result.clone());
                        let rows: Vec<Vec<DataCell>> = result
                            .rows
                            .iter()
                            .map(|row| {
                                row.iter()
                                    .map(|cell| DataCell::from(cell.to_display_string()))
                                    .collect()
                            })
                            .collect();

                        if tab.columns.is_empty() && !result.columns.is_empty() {
                            tab.columns = result.columns.iter().map(|c| c.name.clone()).collect();
                            let cols: Vec<DataColumn> = result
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
                            tab.grid.update(cx, |g, cx| {
                                g.set_data(cols, rows.clone(), cx);
                                g.set_page_data(rows, total, cx);
                            });
                        } else {
                            tab.grid.update(cx, |g, cx| {
                                g.set_page_data(rows, total, cx);
                            });
                        }
                    }
                    Ok(Err(err)) => {
                        tab.grid.update(cx, |g, cx| g.set_loading(false, cx));
                        store.update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, err.to_string(), cx);
                        });
                    }
                    Err(join_err) => {
                        tab.grid.update(cx, |g, cx| g.set_loading(false, cx));
                        store.update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("{join_err}"), cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn current_inspected(&self) -> InspectedCell {
        let Some((row, col)) = self.focused_cell else {
            return InspectedCell {
                column: "None".to_string(),
                value: None,
                fk: None,
            };
        };
        let col_name = self.columns.get(col).cloned().unwrap_or_default();
        let value = self
            .current_rows
            .get(row)
            .and_then(|r| r.get(col))
            .and_then(|v| v.to_display_string());
        let fk = self
            .meta
            .foreign_keys
            .iter()
            .find(|f| f.from_col == col_name)
            .cloned();
        InspectedCell {
            column: col_name,
            value,
            fk,
        }
    }
}

impl Render for TableTab {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::active(cx).colors;
        let title = self.title.clone();
        let elapsed = self.last_elapsed_ms;
        let pending_count = self.staged.len();
        let show_inspector = self.show_inspector;
        let cid = self.connection_id.clone();
        let target = self.target.clone();
        let on_open_sql = self.on_open_sql.clone();
        let on_jump_fk = self.on_jump_fk.clone();
        let engine = self.engine;

        let self_ref = cx.entity().clone();
        let self_ddl = cx.entity().clone();
        let self_exp = cx.entity().clone();
        let self_imp = cx.entity().clone();
        let self_ddl_close = cx.entity().clone();
        let self_del = cx.entity().clone();
        let self_prev = cx.entity().clone();
        let self_commit = cx.entity().clone();
        let self_revert = cx.entity().clone();
        let self_insp = cx.entity().clone();
        let self_insp_close = cx.entity().clone();
        let self_prev_close = cx.entity().clone();
        let self_prev_commit = cx.entity().clone();

        let ddl_modal = self.ddl_text.clone().map(|ddl| {
            let ddl_copy = ddl.clone();
            let body = div().p_5().child(
                div()
                    .p_3()
                    .rounded_md()
                    .bg(c.bg_tertiary)
                    .border_1()
                    .border_color(c.border_subtle)
                    .font_family("FiraCode Nerd Font")
                    .text_xs()
                    .text_color(c.text_primary)
                    .child(ddl),
            );
            let footer = div()
                .w_full()
                .flex()
                .items_center()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("ddl-copy", "Copy DDL")
                        .icon("copy")
                        .size(ControlSize::Sm)
                        .on_click(move |_, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(ddl_copy.clone()));
                        }),
                )
                .child(
                    Button::new("ddl-close", "Close")
                        .size(ControlSize::Sm)
                        .primary()
                        .on_click(move |_, cx| {
                            self_ddl_close.update(cx, |t, cx| {
                                t.ddl_text = None;
                                cx.notify();
                            });
                        }),
                );
            Modal::new(format!("DDL: {}", self.target.display_name()), px(560.0), px(460.0), body)
                .icon("code")
                .footer(footer)
        });

        let preview_modal = self.show_preview_sql.then(|| {
            let stmts = generate_mutation_sql(self.engine, &self.target, &self.staged);
            let body = div()
                .p_5()
                .flex()
                .flex_col()
                .gap_2()
                .children(stmts.into_iter().map(|s| {
                    div()
                        .p_2p5()
                        .rounded_md()
                        .bg(c.bg_tertiary)
                        .border_1()
                        .border_color(c.border_subtle)
                        .font_family("FiraCode Nerd Font")
                        .text_xs()
                        .text_color(c.text_primary)
                        .child(s)
                }));
            let footer = div()
                .w_full()
                .flex()
                .items_center()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("prev-close", "Close")
                        .size(ControlSize::Sm)
                        .ghost()
                        .on_click(move |_, cx| {
                            self_prev_close.update(cx, |t, cx| {
                                t.show_preview_sql = false;
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::new("prev-commit", "Commit Transaction")
                        .size(ControlSize::Sm)
                        .primary()
                        .on_click(move |_, cx| {
                            self_prev_commit.update(cx, |t, cx| t.commit_staged(cx));
                        }),
                );
            Modal::new("Preview SQL Changes", px(560.0), px(420.0), body)
                .icon("code")
                .footer(footer)
        });

        let fk_jump_cb: Option<FkJumpHandler> =
            Some(Box::new(move |fk, val, window, cx| {
                let target_fk = TableTarget {
                    database: target.database.clone(),
                    schema: fk.ref_schema.clone(),
                    table: fk.ref_table.clone(),
                };
                let lit = sql_literal(&CellValue::Text(val));
                let filter = format!("{} = {lit}", fk.ref_col);
                let _ = engine;
                on_jump_fk(cid.clone(), target_fk, filter, window, cx);
            }));

        let cid_sql = self.connection_id.clone();
        let target_sql = self.target.clone();

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .bg(c.bg_primary)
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
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c.text_primary)
                                    .child(title),
                            )
                            .child(
                                Button::new("table-refresh", "Refresh")
                                    .icon("refresh-cw")
                                    .size(ControlSize::Xs)
                                    .ghost()
                                    .on_click(move |_, cx| {
                                        self_ref.update(cx, |this, cx| this.reload(cx));
                                    }),
                            )
                            .child(
                                Button::new("table-open-sql", "Open SQL")
                                    .icon("terminal")
                                    .size(ControlSize::Xs)
                                    .ghost()
                                    .on_click(move |window, cx| {
                                        on_open_sql(cid_sql.clone(), target_sql.clone(), window, cx);
                                    }),
                            )
                            .child(
                                Button::new("table-ddl", "DDL")
                                    .icon("code")
                                    .size(ControlSize::Xs)
                                    .ghost()
                                    .on_click(move |_, cx| {
                                        self_ddl.update(cx, |t, cx| t.open_ddl(cx));
                                    }),
                            )
                            .child(
                                Button::new("table-export", "Export")
                                    .icon("download")
                                    .size(ControlSize::Xs)
                                    .ghost()
                                    .on_click(move |_, cx| {
                                        self_exp.update(cx, |t, cx| t.export_current(cx));
                                    }),
                            )
                            .when(!self.read_only, |el| {
                                el.child(
                                    Button::new("table-import", "Import")
                                        .icon("upload")
                                        .size(ControlSize::Xs)
                                        .ghost()
                                        .on_click(move |_, cx| {
                                            self_imp.update(cx, |t, cx| t.import_file(cx));
                                        }),
                                )
                            })
                            .when(!self.read_only && !self.meta.primary_keys.is_empty(), |el| {
                                el.child(
                                    Button::new("table-del-row", "Delete Row")
                                        .icon("trash-2")
                                        .size(ControlSize::Xs)
                                        .ghost()
                                        .on_click(move |_, cx| {
                                            self_del.update(cx, |this, cx| {
                                                this.stage_delete_focused(cx);
                                            });
                                        }),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_muted)
                                    .child(elapsed.map(|ms| format!("{ms} ms")).unwrap_or_default()),
                            )
                            .child(
                                Button::icon_only("table-insp", "panel-right-open")
                                    .size(ControlSize::Xs)
                                    .active(show_inspector)
                                    .on_click(move |_, cx| {
                                        self_insp.update(cx, |this, cx| {
                                            this.show_inspector = !this.show_inspector;
                                            cx.notify();
                                        });
                                    }),
                            ),
                    ),
            )
            .when(pending_count > 0, |el| {
                el.child(
                    div()
                        .h(px(34.0))
                        .min_h(px(34.0))
                        .px_3()
                        .bg(c.accent_bg)
                        .border_b_1()
                        .border_color(c.accent_border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(Badge::new(format!("{pending_count} unsaved")).accent())
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c.text_secondary)
                                        .child("Pending inline changes ready to commit."),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    Button::new("tbl-prev-sql", "Preview SQL")
                                        .size(ControlSize::Xs)
                                        .on_click(move |_, cx| {
                                            self_prev.update(cx, |t, cx| {
                                                t.show_preview_sql = true;
                                                cx.notify();
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("tbl-revert", "Revert")
                                        .size(ControlSize::Xs)
                                        .ghost()
                                        .on_click(move |_, cx| {
                                            self_revert.update(cx, |t, cx| {
                                                t.staged.clear();
                                                t.reload(cx);
                                                cx.notify();
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("tbl-commit", "Commit")
                                        .size(ControlSize::Xs)
                                        .primary()
                                        .on_click(move |_, cx| {
                                            self_commit.update(cx, |t, cx| t.commit_staged(cx));
                                        }),
                                ),
                        ),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .flex()
                            .flex_col()
                            .child(self.grid.clone()),
                    )
                    .when(show_inspector, |el| {
                        let cell = self.current_inspected();
                        el.child(render_cell_inspector(
                            &cell,
                            move |_, cx| {
                                self_insp_close.update(cx, |this, cx| {
                                    this.show_inspector = false;
                                    cx.notify();
                                });
                            },
                            fk_jump_cb,
                            cx,
                        ))
                    }),
            )
            .when_some(preview_modal, |el, m| el.child(m))
            .when_some(ddl_modal, |el, m| el.child(m))
    }
}
