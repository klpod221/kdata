// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{
    div, px, App, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement, Render,
    Styled, Window,
};
use kdata_core::models::{TablePageQuery, TableTarget};
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::button::Button;
use klpod221_ui::ui::data_table::{
    DataCell, DataColumn, DataTable, DataTableAction, SortDirection, TableQuery,
};
use klpod221_ui::ui::size::ControlSize;
use klpod221_ui::ui::toast::ToastKind;

use crate::state::AppStoreHandle;

type OpenSqlCb = Box<dyn Fn(String, TableTarget, &mut Window, &mut App) + 'static>;

pub struct TableTab {
    pub id: String,
    pub title: String,
    pub connection_id: String,
    pub target: TableTarget,
    grid: Entity<DataTable>,
    columns: Vec<String>,
    page_size: usize,
    last_elapsed_ms: Option<u64>,
    on_open_sql: Option<OpenSqlCb>,
}

impl TableTab {
    pub fn new(
        id: String,
        connection_id: String,
        target: TableTarget,
        page_size: usize,
        on_open_sql: impl Fn(String, TableTarget, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let ent = cx.entity().clone();
        let grid = cx.new(|cx| {
            DataTable::new(Vec::new(), Vec::new(), cx)
                .table_name(target.table.clone())
                .lazy_mode(true)
                .page_size(page_size)
                .empty_text("No rows in table")
                .with_on_action(move |action, _window, cx| {
                    if let DataTableAction::QueryChanged(q) = action {
                        ent.update(cx, |tab, cx| tab.load_page(q, cx));
                    }
                })
        });

        let mut tab = Self {
            id,
            title: target.display_name(),
            connection_id,
            target,
            grid,
            columns: Vec::new(),
            page_size,
            last_elapsed_ms: None,
            on_open_sql: Some(Box::new(on_open_sql)),
        };
        tab.reload(cx);
        tab
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let q = self.grid.read(cx).query(cx);
        self.load_page(q, cx);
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

        let sort_col = q
            .sort
            .and_then(|s| self.columns.get(s.column).cloned());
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
}

impl Render for TableTab {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::active(cx).colors;
        let title = self.title.clone();
        let elapsed = self.last_elapsed_ms;
        let cid = self.connection_id.clone();
        let target = self.target.clone();
        let on_open_sql = self.on_open_sql.take();
        let on_open_sql_render = on_open_sql.map(std::rc::Rc::new);
        let on_open_sql_restore = on_open_sql_render.clone();

        let self_ref = cx.entity().clone();
        let toolbar = div()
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
                                if let Some(cb) = &on_open_sql_render {
                                    cb(cid.clone(), target.clone(), window, cx);
                                }
                            }),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(c.text_muted)
                    .child(elapsed.map(|ms| format!("{ms} ms")).unwrap_or_default()),
            );

        if let Some(cb) = on_open_sql_restore {
            self.on_open_sql = Some(Box::new(move |a, b, w, cx| cb(a, b, w, cx)));
        }

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .bg(c.bg_primary)
            .child(toolbar)
            .child(div().flex_1().min_h_0().w_full().flex().flex_col().child(self.grid.clone()))
    }
}
