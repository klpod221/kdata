// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui::{
    div, px, App, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window,
};
use kdata_core::models::{SchemaNode, SchemaNodeKind, TableTarget};
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::badge::Badge;
use klpod221_ui::ui::icon::icon;
use klpod221_ui::ui::modal::Modal;
use klpod221_ui::ui::size::ControlSize;
use klpod221_ui::ui::text_input::TextInput;

use crate::state::{ActiveModal, AppStoreHandle};

type NewQueryPaletteCb = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
type OpenTablePaletteCb = Rc<dyn Fn(String, TableTarget, &mut Window, &mut App) + 'static>;
type OpenSavedPaletteCb = Rc<dyn Fn(String, String, String, &mut Window, &mut App) + 'static>;

pub struct PaletteCallbacks {
    pub on_new_query: NewQueryPaletteCb,
    pub on_open_table: OpenTablePaletteCb,
    pub on_open_saved: OpenSavedPaletteCb,
}

enum PaletteEntryKind {
    NewConn,
    NewQuery,
    ToggleHistory,
    Settings,
    Connect(String),
    OpenTable(String, TableTarget),
    OpenSaved(String, String, String),
}

struct PaletteItem {
    id: String,
    label: String,
    badge: String,
    icon: &'static str,
    kind: PaletteEntryKind,
}

fn collect_tables(conn_id: &str, nodes: &[SchemaNode], out: &mut Vec<PaletteItem>) {
    for n in nodes {
        if matches!(n.kind, SchemaNodeKind::Table | SchemaNodeKind::View) {
            out.push(PaletteItem {
                id: format!("tbl:{conn_id}:{}", n.id),
                label: if n.schema.is_empty() || n.schema == "main" {
                    n.label.clone()
                } else {
                    format!("{}.{}", n.schema, n.label)
                },
                badge: n.detail.clone(),
                icon: n.kind.icon_name(),
                kind: PaletteEntryKind::OpenTable(
                    conn_id.to_string(),
                    TableTarget {
                        database: String::new(),
                        schema: n.schema.clone(),
                        table: n.label.clone(),
                    },
                ),
            });
        }
        collect_tables(conn_id, &n.children, out);
    }
}

pub struct CommandPalette {
    input: Entity<TextInput>,
    callbacks: PaletteCallbacks,
}

impl CommandPalette {
    pub fn new(callbacks: PaletteCallbacks, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            TextInput::new("Search tables, connections, saved queries, actions...", cx)
                .size(ControlSize::Md)
                .with_left_icon("search")
        });
        Self { input, callbacks }
    }
}

impl Render for CommandPalette {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::active(cx).colors;
        let query = self.input.read(cx).value().trim().to_ascii_lowercase();
        let store = AppStoreHandle::get(cx);

        let mut items = vec![
            PaletteItem {
                id: "act-new-conn".into(),
                label: "New Connection".into(),
                badge: "ACTION".into(),
                icon: "plus",
                kind: PaletteEntryKind::NewConn,
            },
            PaletteItem {
                id: "act-new-q".into(),
                label: "New Query Tab".into(),
                badge: "ACTION".into(),
                icon: "terminal",
                kind: PaletteEntryKind::NewQuery,
            },
            PaletteItem {
                id: "act-hist".into(),
                label: "Toggle History / Saved Queries".into(),
                badge: "ACTION".into(),
                icon: "history",
                kind: PaletteEntryKind::ToggleHistory,
            },
            PaletteItem {
                id: "act-set".into(),
                label: "Open Settings".into(),
                badge: "ACTION".into(),
                icon: "settings",
                kind: PaletteEntryKind::Settings,
            },
        ];

        {
            let s = store.read(cx);
            for conn in &s.connections {
                items.push(PaletteItem {
                    id: format!("conn:{}", conn.id),
                    label: format!("Connect: {}", conn.name),
                    badge: conn.engine.short_badge().to_string(),
                    icon: "database",
                    kind: PaletteEntryKind::Connect(conn.id.clone()),
                });
            }
            for (cid, tree) in &s.schema_trees {
                collect_tables(cid, tree, &mut items);
            }
            for sq in &s.saved_queries {
                items.push(PaletteItem {
                    id: format!("sq:{}", sq.id),
                    label: sq.name.clone(),
                    badge: "SAVED".into(),
                    icon: "save",
                    kind: PaletteEntryKind::OpenSaved(
                        sq.connection_id.clone(),
                        sq.database.clone(),
                        sq.sql.clone(),
                    ),
                });
            }
        }

        let filtered: Vec<PaletteItem> = items
            .into_iter()
            .filter(|item| {
                query.is_empty()
                    || item.label.to_ascii_lowercase().contains(&query)
                    || item.badge.to_ascii_lowercase().contains(&query)
            })
            .take(20)
            .collect();

        let on_new_q = self.callbacks.on_new_query.clone();
        let on_open_tbl = self.callbacks.on_open_table.clone();
        let on_open_saved = self.callbacks.on_open_saved.clone();
        let store_close = store.clone();

        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.input.clone())
            .child(
                div()
                    .id("palette-list")
                    .max_h(px(360.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .children(filtered.into_iter().map(|item| {
                        let s_click = store.clone();
                        let q_cb = on_new_q.clone();
                        let t_cb = on_open_tbl.clone();
                        let sq_cb = on_open_saved.clone();
                        let kind = item.kind;
                        div()
                            .id(SharedString::from(item.id))
                            .px_2p5()
                            .py_1p5()
                            .rounded_md()
                            .cursor_pointer()
                            .hover(|s| s.bg(c.surface_hover))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .on_click(move |_, window, cx| {
                                s_click.update(cx, |s, cx| {
                                    s.show_palette = false;
                                    cx.notify();
                                });
                                match &kind {
                                    PaletteEntryKind::NewConn => {
                                        s_click.update(cx, |s, cx| {
                                            s.active_modal = ActiveModal::Connection(None);
                                            cx.notify();
                                        });
                                    }
                                    PaletteEntryKind::NewQuery => q_cb(window, cx),
                                    PaletteEntryKind::ToggleHistory => {
                                        s_click.update(cx, |s, cx| {
                                            s.show_history = !s.show_history;
                                            cx.notify();
                                        });
                                    }
                                    PaletteEntryKind::Settings => {
                                        s_click.update(cx, |s, cx| {
                                            s.active_modal = ActiveModal::Settings;
                                            cx.notify();
                                        });
                                    }
                                    PaletteEntryKind::Connect(id) => {
                                        s_click.update(cx, |s, cx| {
                                            s.connect_connection(id.clone(), cx);
                                        });
                                    }
                                    PaletteEntryKind::OpenTable(cid, target) => {
                                        t_cb(cid.clone(), target.clone(), window, cx);
                                    }
                                    PaletteEntryKind::OpenSaved(cid, db, sql) => {
                                        sq_cb(cid.clone(), db.clone(), sql.clone(), window, cx);
                                    }
                                }
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon(item.icon, 13.0, c.text_muted))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(c.text_primary)
                                            .child(item.label),
                                    ),
                            )
                            .child(Badge::new(item.badge).xs())
                    })),
            );

        Modal::new("Command Palette (Ctrl+K)", px(520.0), px(460.0), body)
            .icon("command")
            .on_close(move |_, cx| {
                store_close.update(cx, |s, cx| {
                    s.show_palette = false;
                    cx.notify();
                });
            })
    }
}
