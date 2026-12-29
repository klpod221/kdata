// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement, Render, SharedString, Styled,
    Window,
};
use kdata_core::models::TableTarget;
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::button::Button;
use klpod221_ui::ui::icon::icon;
use klpod221_ui::ui::resize_handle::ResizeHandle;
use klpod221_ui::ui::size::ControlSize;
use klpod221_ui::ui::status_bar::{StatusBar, StatusBarItem};
use klpod221_ui::ui::text_input::TextInput;
use klpod221_ui::ui::toast::render_toast_stack;
use uuid::Uuid;

use crate::state::{ActiveModal, AppStoreHandle};
use crate::ui::connection_modal::ConnectionModal;
use crate::ui::history_drawer::render_history_drawer;
use crate::ui::query_tab::QueryTab;
use crate::ui::settings_modal::render_settings_modal;
use crate::ui::sidebar::render_sidebar;
use crate::ui::table_tab::TableTab;
use crate::ui::top_bar::render_top_bar;

pub enum WorkspaceTab {
    Query(Entity<QueryTab>),
    Table(Entity<TableTab>),
}

impl WorkspaceTab {
    pub fn id(&self, cx: &gpui::App) -> String {
        match self {
            Self::Query(e) => e.read(cx).id.clone(),
            Self::Table(e) => e.read(cx).id.clone(),
        }
    }

    pub fn title(&self, cx: &gpui::App) -> String {
        match self {
            Self::Query(e) => e.read(cx).title.clone(),
            Self::Table(e) => e.read(cx).title.clone(),
        }
    }

    pub fn icon_name(&self) -> &'static str {
        match self {
            Self::Query(_) => "terminal",
            Self::Table(_) => "layout-grid",
        }
    }
}

pub struct AppShell {
    filter_input: Entity<TextInput>,
    tabs: Vec<WorkspaceTab>,
    active_tab_id: Option<String>,
    connection_modal: Option<Entity<ConnectionModal>>,
    last_modal_sig: ActiveModal,
    resizing_sidebar: bool,
    query_counter: usize,
}

impl AppShell {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = AppStoreHandle::get(cx);
        cx.observe(&store, |this, store, cx| {
            let modal = store.read(cx).active_modal.clone();
            if modal != this.last_modal_sig {
                this.last_modal_sig = modal.clone();
                this.connection_modal = match modal {
                    ActiveModal::Connection(cfg) => Some(cx.new(|cx| ConnectionModal::new(cfg, cx))),
                    _ => None,
                };
            }
            cx.notify();
        })
        .detach();

        let filter_input = cx.new(|cx| {
            TextInput::new("Filter connections & tables...", cx)
                .size(ControlSize::Sm)
                .with_left_icon("search")
        });

        Self {
            filter_input,
            tabs: Vec::new(),
            active_tab_id: None,
            connection_modal: None,
            last_modal_sig: ActiveModal::None,
            resizing_sidebar: false,
            query_counter: 0,
        }
    }

    pub fn open_query_tab(
        &mut self,
        connection_id: String,
        database: String,
        initial_sql: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.query_counter += 1;
        let id = Uuid::new_v4().to_string();
        let title = format!("Query {}", self.query_counter);
        let tab = cx.new(|cx| {
            QueryTab::new(id.clone(), title, connection_id, database, initial_sql, window, cx)
        });
        self.tabs.push(WorkspaceTab::Query(tab));
        self.active_tab_id = Some(id);
        cx.notify();
    }

    pub fn open_table_query_tab(
        &mut self,
        connection_id: String,
        target: TableTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = Uuid::new_v4().to_string();
        let tab = cx.new(|cx| QueryTab::for_table_query(id.clone(), connection_id, &target, window, cx));
        self.tabs.push(WorkspaceTab::Query(tab));
        self.active_tab_id = Some(id);
        cx.notify();
    }

    pub fn open_table_tab(
        &mut self,
        connection_id: String,
        target: TableTarget,
        cx: &mut Context<Self>,
    ) {
        let existing_id = self.tabs.iter().find_map(|t| match t {
            WorkspaceTab::Table(e)
                if e.read(cx).connection_id == connection_id
                    && e.read(cx).target == target =>
            {
                Some(e.read(cx).id.clone())
            }
            _ => None,
        });
        if let Some(eid) = existing_id {
            self.active_tab_id = Some(eid);
            cx.notify();
            return;
        }

        let page_size = AppStoreHandle::get(cx).read(cx).settings.page_size;
        let id = Uuid::new_v4().to_string();
        let shell_ent = cx.entity().clone();
        let tab = cx.new(|cx| {
            TableTab::new(
                id.clone(),
                connection_id,
                target,
                page_size,
                move |cid, t, window, cx| {
                    shell_ent.update(cx, |shell, cx| {
                        shell.open_table_query_tab(cid, t, window, cx);
                    });
                },
                cx,
            )
        });
        self.tabs.push(WorkspaceTab::Table(tab));
        self.active_tab_id = Some(id);
        cx.notify();
    }

    fn close_tab(&mut self, id: &str, cx: &mut Context<Self>) {
        self.tabs.retain(|t| t.id(cx) != id);
        if self.active_tab_id.as_deref() == Some(id) {
            self.active_tab_id = self.tabs.last().map(|t| t.id(cx));
        }
        cx.notify();
    }

    fn on_mouse_move(&mut self, ev: &MouseMoveEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.resizing_sidebar {
            let next_w = f32::from(ev.position.x).clamp(200.0, 460.0);
            AppStoreHandle::get(cx).update(cx, |s, cx| {
                s.sidebar_width = next_w;
                cx.notify();
            });
        }
    }

    fn on_mouse_up(&mut self, _ev: &MouseUpEvent, _window: &mut Window, _cx: &mut Context<Self>) {
        self.resizing_sidebar = false;
    }
}

impl Render for AppShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::active(cx).colors;
        let store = AppStoreHandle::get(cx);
        let (sidebar_width, show_history, active_modal, status_text, active_count, toasts) = {
            let s = store.read(cx);
            (
                s.sidebar_width,
                s.show_history,
                s.active_modal.clone(),
                s.status_text.clone(),
                s.active_drivers.len(),
                s.toasts.clone(),
            )
        };

        let shell_for_new_q = cx.entity().clone();
        let shell_for_tbl = cx.entity().clone();
        let shell_for_sb_q = cx.entity().clone();
        let shell_for_hist = cx.entity().clone();
        let shell_for_welcome_q = cx.entity().clone();
        let store_welcome_conn = store.clone();

        let top_bar = render_top_bar(
            show_history,
            move |window, cx| {
                let first_conn = AppStoreHandle::get(cx)
                    .read(cx)
                    .active_drivers
                    .keys()
                    .next()
                    .cloned()
                    .or_else(|| {
                        AppStoreHandle::get(cx)
                            .read(cx)
                            .connections
                            .first()
                            .map(|c| c.id.clone())
                    })
                    .unwrap_or_default();
                shell_for_new_q.update(cx, |shell, cx| {
                    shell.open_query_tab(first_conn, String::new(), String::new(), window, cx);
                });
            },
            cx,
        );

        let sidebar = render_sidebar(
            &self.filter_input,
            sidebar_width,
            Arc::new(move |cid, target, _window, cx| {
                shell_for_tbl.update(cx, |shell, cx| {
                    shell.open_table_tab(cid, target, cx);
                });
            }),
            Arc::new(move |cid, db, window, cx| {
                shell_for_sb_q.update(cx, |shell, cx| {
                    shell.open_query_tab(cid, db, String::new(), window, cx);
                });
            }),
            cx,
        );

        let active_tab_id = self.active_tab_id.clone();
        let tab_bar = div()
            .h(px(34.0))
            .min_h(px(34.0))
            .w_full()
            .bg(c.bg_secondary)
            .border_b_1()
            .border_color(c.border_subtle)
            .flex()
            .items_center()
            .overflow_hidden()
            .children(self.tabs.iter().map(|tab| {
                let tid = tab.id(cx);
                let title = tab.title(cx);
                let icon_name = tab.icon_name();
                let is_active = active_tab_id.as_deref() == Some(tid.as_str());
                let tid_select = tid.clone();
                let tid_close = tid.clone();
                let shell_sel = cx.entity().clone();
                let shell_cls = cx.entity().clone();

                div()
                    .id(SharedString::from(format!("ws-tab-{tid}")))
                    .h_full()
                    .px_3()
                    .border_r_1()
                    .border_color(c.border_subtle)
                    .bg(if is_active { c.bg_primary } else { c.bg_secondary })
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        shell_sel.update(cx, |shell, cx| {
                            shell.active_tab_id = Some(tid_select.clone());
                            cx.notify();
                        });
                    })
                    .child(icon(
                        icon_name,
                        12.0,
                        if is_active { c.accent } else { c.text_muted },
                    ))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(if is_active {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if is_active {
                                c.text_primary
                            } else {
                                c.text_secondary
                            })
                            .child(title),
                    )
                    .child(
                        Button::icon_only(
                            SharedString::from(format!("ws-tab-x-{tid}")),
                            "x",
                        )
                        .size(ControlSize::Xs)
                        .on_click(move |_, cx| {
                            shell_cls.update(cx, |shell, cx| {
                                shell.close_tab(&tid_close, cx);
                            });
                        }),
                    )
            }));

        let active_content = active_tab_id.as_deref().and_then(|aid| {
            self.tabs.iter().find(|t| t.id(cx) == aid)
        });

        let workspace_area = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(c.bg_primary)
            .when(!self.tabs.is_empty(), |el| el.child(tab_bar))
            .child(match active_content {
                Some(WorkspaceTab::Query(q)) => div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(q.clone()),
                Some(WorkspaceTab::Table(t)) => div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(t.clone()),
                None => div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(icon("database", 42.0, c.accent))
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_primary)
                            .child("Welcome to KData"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_muted)
                            .child("Connect to SQLite or PostgreSQL, browse schemas, and run queries at native speed."),
                    )
                    .child(
                        div()
                            .mt_2()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("welcome-add", "New Connection")
                                    .icon("plus")
                                    .size(ControlSize::Md)
                                    .primary()
                                    .on_click(move |_, cx| {
                                        store_welcome_conn.update(cx, |s, cx| {
                                            s.active_modal = ActiveModal::Connection(None);
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                Button::new("welcome-query", "Open SQL Editor")
                                    .icon("terminal")
                                    .size(ControlSize::Md)
                                    .on_click(move |window, cx| {
                                        shell_for_welcome_q.update(cx, |shell, cx| {
                                            shell.open_query_tab(
                                                String::new(),
                                                String::new(),
                                                "SELECT 1;\n".to_string(),
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            ),
                    ),
            });

        let store_dismiss = store.clone();
        let status_bar = StatusBar::new()
            .left(
                StatusBarItem::new(status_text).dot(if active_count > 0 {
                    gpui::rgb(0x10b981)
                } else {
                    c.text_dim
                }),
            )
            .right(StatusBarItem::new(format!(
                "{active_count} active connection(s)"
            )));

        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(c.bg_primary)
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .child(top_bar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .child(sidebar)
                    .child(
                        ResizeHandle::vertical("sidebar-resize")
                            .active(self.resizing_sidebar)
                            .on_mouse_down(cx.listener(|this, _, _, _| {
                                this.resizing_sidebar = true;
                            })),
                    )
                    .child(workspace_area)
                    .when(show_history, |el| {
                        el.child(render_history_drawer(
                            Arc::new(move |cid, db, sql, window, cx| {
                                shell_for_hist.update(cx, |shell, cx| {
                                    shell.open_query_tab(cid, db, sql, window, cx);
                                });
                            }),
                            cx,
                        ))
                    }),
            )
            .child(status_bar)
            .when_some(self.connection_modal.clone(), |el, modal| el.child(modal))
            .when(matches!(active_modal, ActiveModal::Settings), |el| {
                el.child(render_settings_modal(cx))
            })
            .when(!toasts.is_empty(), |el| {
                el.child(render_toast_stack(&toasts, move |id, cx| {
                    store_dismiss.update(cx, |s, cx| s.dismiss_toast(id, cx));
                }))
            })
    }
}
