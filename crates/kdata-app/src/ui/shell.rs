// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement, Render, Styled,
    Window,
};
use kdata_core::models::{TableTarget, WorkspaceTabRecord};
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::button::Button;
use klpod221_ui::ui::context_menu::{context_menu_store, render_context_menu_overlay};
use klpod221_ui::ui::kbd::Kbd;
use klpod221_ui::ui::resize_handle::ResizeHandle;
use klpod221_ui::ui::size::ControlSize;
use klpod221_ui::ui::status_bar::{StatusBar, StatusBarItem};
use klpod221_ui::ui::text_input::TextInput;
use klpod221_ui::ui::toast::render_toast_stack;
use uuid::Uuid;

use crate::state::{ActiveModal, AppStoreHandle};
use crate::ui::command_palette::{CommandPalette, PaletteCallbacks};
use crate::ui::connection_modal::ConnectionModal;
use crate::ui::history_drawer::render_history_drawer;
use crate::ui::query_tab::QueryTab;
use crate::ui::settings_modal::SettingsModal;
use crate::ui::sidebar::render_sidebar;
use crate::ui::table_tab::{TableTab, TableTabCallbacks};
use crate::ui::top_bar::{render_top_bar, TopBarCallbacks, TopBarTab};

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
    settings_modal: Option<Entity<SettingsModal>>,
    command_palette: Option<Entity<CommandPalette>>,
    last_modal_sig: ActiveModal,
    last_palette_open: bool,
    show_saved_tab: bool,
    resizing_sidebar: bool,
    query_counter: usize,
}

impl AppShell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = AppStoreHandle::get(cx);
        let ctx_menu = context_menu_store(cx);
        cx.observe(&ctx_menu, |_, _, cx| cx.notify()).detach();
        cx.observe(&store, |this, store, cx| {
            let (modal, palette_open) = {
                let s = store.read(cx);
                (s.active_modal.clone(), s.show_palette)
            };
            if modal != this.last_modal_sig {
                this.last_modal_sig = modal.clone();
                this.connection_modal = match &modal {
                    ActiveModal::Connection(cfg) => {
                        let cfg = cfg.clone();
                        Some(cx.new(|cx| ConnectionModal::new(cfg.map(|b| *b), cx)))
                    }
                    _ => None,
                };
                this.settings_modal = if matches!(modal, ActiveModal::Settings) {
                    Some(cx.new(SettingsModal::new))
                } else {
                    None
                };
            }
            if palette_open != this.last_palette_open {
                this.last_palette_open = palette_open;
                this.command_palette = if palette_open {
                    let s_new_q = cx.entity().clone();
                    let s_tbl = cx.entity().clone();
                    let s_saved = cx.entity().clone();
                    Some(cx.new(|cx| {
                        CommandPalette::new(
                            PaletteCallbacks {
                                on_new_query: std::rc::Rc::new(move |window, cx| {
                                    let first = AppStoreHandle::get(cx)
                                        .read(cx)
                                        .connections
                                        .first()
                                        .map(|c| c.id.clone())
                                        .unwrap_or_default();
                                    s_new_q.update(cx, |sh, cx| {
                                        sh.open_query_tab(first, String::new(), String::new(), window, cx);
                                    });
                                }),
                                on_open_table: std::rc::Rc::new(move |cid, target, _w, cx| {
                                    s_tbl.update(cx, |sh, cx| sh.open_table_tab(cid, target, cx));
                                }),
                                on_open_saved: std::rc::Rc::new(move |cid, db, sql, w, cx| {
                                    s_saved.update(cx, |sh, cx| {
                                        sh.open_query_tab(cid, db, sql, w, cx);
                                    });
                                }),
                            },
                            cx,
                        )
                    }))
                } else {
                    None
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

        let mut shell = Self {
            filter_input,
            tabs: Vec::new(),
            active_tab_id: None,
            connection_modal: None,
            settings_modal: None,
            command_palette: None,
            last_modal_sig: ActiveModal::None,
            last_palette_open: false,
            show_saved_tab: false,
            resizing_sidebar: false,
            query_counter: 0,
        };
        let saved_tabs = store.read(cx).metadata.lock().load_workspace_tabs().unwrap_or_default();
        for rec in saved_tabs {
            if rec.kind == "query" {
                shell.open_query_tab_no_persist(rec, window, cx);
            }
        }
        shell
    }

    fn persist_tabs(&self, cx: &gpui::App) {
        let records: Vec<WorkspaceTabRecord> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(idx, tab)| match tab {
                WorkspaceTab::Query(q) => {
                    let qr = q.read(cx);
                    WorkspaceTabRecord {
                        id: qr.id.clone(),
                        kind: "query".to_string(),
                        title: qr.title.clone(),
                        connection_id: qr.connection_id.clone(),
                        database: qr.database.clone(),
                        schema: String::new(),
                        table_name: String::new(),
                        sql: qr.current_sql(cx),
                        position: idx,
                    }
                }
                WorkspaceTab::Table(t) => {
                    let tr = t.read(cx);
                    WorkspaceTabRecord {
                        id: tr.id.clone(),
                        kind: "table".to_string(),
                        title: tr.title.clone(),
                        connection_id: tr.connection_id.clone(),
                        database: tr.target.database.clone(),
                        schema: tr.target.schema.clone(),
                        table_name: tr.target.table.clone(),
                        sql: String::new(),
                        position: idx,
                    }
                }
            })
            .collect();
        let _ = AppStoreHandle::get(cx).read(cx).metadata.lock().save_workspace_tabs(&records);
    }

    fn open_query_tab_no_persist(
        &mut self,
        rec: WorkspaceTabRecord,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = rec.id.clone();
        let tab = cx.new(|cx| {
            QueryTab::new(
                rec.id,
                rec.title,
                rec.connection_id,
                rec.database,
                rec.sql,
                window,
                cx,
            )
        });
        self.tabs.push(WorkspaceTab::Query(tab));
        self.active_tab_id = Some(id);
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
        self.persist_tabs(cx);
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
        self.persist_tabs(cx);
        cx.notify();
    }

    pub fn open_table_tab(
        &mut self,
        connection_id: String,
        target: TableTarget,
        cx: &mut Context<Self>,
    ) {
        self.open_table_tab_filtered(connection_id, target, None, cx);
    }

    pub fn open_table_tab_filtered(
        &mut self,
        connection_id: String,
        target: TableTarget,
        initial_filter: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if initial_filter.is_none() {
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
        }

        let page_size = AppStoreHandle::get(cx).read(cx).settings.page_size;
        let id = Uuid::new_v4().to_string();
        let shell_sql = cx.entity().clone();
        let shell_fk = cx.entity().clone();
        let tab = cx.new(|cx| {
            TableTab::new(
                id.clone(),
                connection_id,
                target,
                initial_filter,
                page_size,
                TableTabCallbacks {
                    on_open_sql: std::rc::Rc::new(move |cid, t, window, cx| {
                        shell_sql.update(cx, |shell, cx| {
                            shell.open_table_query_tab(cid, t, window, cx);
                        });
                    }),
                    on_jump_fk: std::rc::Rc::new(move |cid, t, filter, _window, cx| {
                        shell_fk.update(cx, |shell, cx| {
                            shell.open_table_tab_filtered(cid, t, Some(filter), cx);
                        });
                    }),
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
        self.persist_tabs(cx);
        cx.notify();
    }

    fn on_shell_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if ev.keystroke.modifiers.control && ev.keystroke.key == "k" {
            AppStoreHandle::get(cx).update(cx, |s, cx| {
                s.show_palette = !s.show_palette;
                cx.notify();
            });
        } else if ev.keystroke.key == "escape" {
            AppStoreHandle::get(cx).update(cx, |s, cx| {
                if s.show_palette {
                    s.show_palette = false;
                    cx.notify();
                } else if !matches!(s.active_modal, ActiveModal::None) {
                    s.active_modal = ActiveModal::None;
                    cx.notify();
                }
            });
        }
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::active(cx).colors;
        let store = AppStoreHandle::get(cx);
        let (sidebar_open, sidebar_width, show_history, status_text, active_count, toasts) = {
            let s = store.read(cx);
            (
                s.sidebar_open,
                s.sidebar_width,
                s.show_history,
                s.status_text.clone(),
                s.active_drivers.len(),
                s.toasts.clone(),
            )
        };

        let shell_for_new_q = cx.entity().clone();
        let shell_for_sel = cx.entity().clone();
        let shell_for_cls = cx.entity().clone();
        let shell_for_tbl = cx.entity().clone();
        let shell_for_sb_q = cx.entity().clone();
        let shell_for_hist = cx.entity().clone();
        let shell_for_welcome_q = cx.entity().clone();
        let store_welcome_conn = store.clone();

        let active_tab_id = self.active_tab_id.clone();
        let topbar_tabs: Vec<TopBarTab> = self
            .tabs
            .iter()
            .map(|tab| {
                let id = tab.id(cx);
                let active = active_tab_id.as_deref() == Some(id.as_str());
                TopBarTab {
                    id,
                    title: tab.title(cx),
                    icon_name: tab.icon_name(),
                    active,
                }
            })
            .collect();

        let top_bar = render_top_bar(
            sidebar_open,
            show_history,
            topbar_tabs,
            TopBarCallbacks {
                on_select_tab: Rc::new(move |tid, _window, cx| {
                    shell_for_sel.update(cx, |shell, cx| {
                        shell.active_tab_id = Some(tid);
                        cx.notify();
                    });
                }),
                on_close_tab: Rc::new(move |tid, _window, cx| {
                    shell_for_cls.update(cx, |shell, cx| {
                        shell.close_tab(&tid, cx);
                    });
                }),
                on_new_query: Rc::new(move |window, cx| {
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
                }),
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
                    .child(img("images/logo_256.png").size(px(56.0)))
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
                            .child("Connect to SQLite, PostgreSQL, MySQL, MSSQL, Redis, or MongoDB and run queries at native speed."),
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
                    )
                    .child(
                        div()
                            .mt_3()
                            .flex()
                            .items_center()
                            .gap_4()
                            .text_xs()
                            .text_color(c.text_dim)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(Kbd::new("Ctrl+K"))
                                    .child("Command Palette"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(Kbd::new("Ctrl+N"))
                                    .child("New Query"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(Kbd::new("Ctrl+Enter"))
                                    .child("Run"),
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

        let show_saved_tab = self.show_saved_tab;
        let shell_saved_toggle = cx.entity().clone();
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(c.bg_primary)
            .on_key_down(cx.listener(Self::on_shell_key_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .child(top_bar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .when(sidebar_open, |el| {
                        el.child(sidebar).child(
                            ResizeHandle::vertical("sidebar-resize")
                                .active(self.resizing_sidebar)
                                .on_mouse_down(cx.listener(|this, _, _, _| {
                                    this.resizing_sidebar = true;
                                })),
                        )
                    })
                    .child(workspace_area)
                    .when(show_history, |el| {
                        el.child(render_history_drawer(
                            show_saved_tab,
                            move |is_saved, _, cx| {
                                shell_saved_toggle.update(cx, |sh, cx| {
                                    sh.show_saved_tab = is_saved;
                                    cx.notify();
                                });
                            },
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
            .when_some(self.command_palette.clone(), |el, pal| el.child(pal))
            .when_some(self.connection_modal.clone(), |el, modal| el.child(modal))
            .when_some(self.settings_modal.clone(), |el, modal| el.child(modal))
            .when(!toasts.is_empty(), |el| {
                el.child(render_toast_stack(&toasts, move |id, cx| {
                    store_dismiss.update(cx, |s, cx| s.dismiss_toast(id, cx));
                }))
            })
            .when_some(render_context_menu_overlay(window, cx), |el, menu| {
                el.child(menu)
            })
    }
}
