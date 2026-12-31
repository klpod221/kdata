// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui::{
    div, px, App, AppContext, Context, Entity, Focusable, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window,
};
use kdata_core::models::{SchemaNode, SchemaNodeKind, TableTarget};
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::badge::Badge;
use klpod221_ui::ui::icon::icon;
use klpod221_ui::ui::modal::Modal;
use klpod221_ui::ui::size::ControlSize;
use klpod221_ui::ui::text_input::{TextInput, TextInputAction};

use crate::state::{ActiveModal, AppStoreHandle};

type NewQueryPaletteCb = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
type OpenTablePaletteCb = Rc<dyn Fn(String, TableTarget, &mut Window, &mut App) + 'static>;
type OpenSavedPaletteCb = Rc<dyn Fn(String, String, String, &mut Window, &mut App) + 'static>;

pub struct PaletteCallbacks {
    pub on_new_query: NewQueryPaletteCb,
    pub on_open_table: OpenTablePaletteCb,
    pub on_open_saved: OpenSavedPaletteCb,
}

#[derive(Clone)]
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
    selected_idx: usize,
    needs_focus: bool,
}

impl CommandPalette {
    pub fn new(callbacks: PaletteCallbacks, cx: &mut Context<Self>) -> Self {
        let ent_submit = cx.entity().clone();
        let input = cx.new(|cx| {
            TextInput::new("Search tables, connections, saved queries, actions...", cx)
                .size(ControlSize::Md)
                .with_left_icon("search")
                .with_on_event(move |action, window, cx| match action {
                    TextInputAction::Changed => {
                        ent_submit.update(cx, |this, cx| {
                            this.selected_idx = 0;
                            cx.notify();
                        });
                    }
                    TextInputAction::Submit(_) => {
                        ent_submit.update(cx, |this, cx| this.execute_selected(window, cx));
                    }
                    TextInputAction::Escape => {
                        AppStoreHandle::get(cx).update(cx, |s, cx| {
                            s.show_palette = false;
                            cx.notify();
                        });
                    }
                    _ => {}
                })
        });
        Self {
            input,
            callbacks,
            selected_idx: 0,
            needs_focus: true,
        }
    }

    fn filtered_items(&self, cx: &App) -> Vec<PaletteItem> {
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

        items
            .into_iter()
            .filter(|item| {
                query.is_empty()
                    || item.label.to_ascii_lowercase().contains(&query)
                    || item.badge.to_ascii_lowercase().contains(&query)
            })
            .take(20)
            .collect()
    }

    fn execute_kind(&self, kind: &PaletteEntryKind, window: &mut Window, cx: &mut App) {
        let store = AppStoreHandle::get(cx);
        store.update(cx, |s, cx| {
            s.show_palette = false;
            cx.notify();
        });
        match kind {
            PaletteEntryKind::NewConn => {
                store.update(cx, |s, cx| {
                    s.active_modal = ActiveModal::Connection(None);
                    cx.notify();
                });
            }
            PaletteEntryKind::NewQuery => (self.callbacks.on_new_query)(window, cx),
            PaletteEntryKind::ToggleHistory => {
                store.update(cx, |s, cx| {
                    s.show_history = !s.show_history;
                    cx.notify();
                });
            }
            PaletteEntryKind::Settings => {
                store.update(cx, |s, cx| {
                    s.active_modal = ActiveModal::Settings;
                    cx.notify();
                });
            }
            PaletteEntryKind::Connect(id) => {
                store.update(cx, |s, cx| {
                    s.connect_connection(id.clone(), cx);
                });
            }
            PaletteEntryKind::OpenTable(cid, target) => {
                (self.callbacks.on_open_table)(cid.clone(), target.clone(), window, cx);
            }
            PaletteEntryKind::OpenSaved(cid, db, sql) => {
                (self.callbacks.on_open_saved)(cid.clone(), db.clone(), sql.clone(), window, cx);
            }
        }
    }

    fn execute_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let filtered = self.filtered_items(cx);
        if let Some(item) = filtered.get(self.selected_idx.min(filtered.len().saturating_sub(1))) {
            let kind = item.kind.clone();
            self.execute_kind(&kind, window, cx);
        }
    }

    fn on_key_down(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let len = self.filtered_items(cx).len();
        match event.keystroke.key.as_str() {
            "up" if len > 0 => {
                self.selected_idx = if self.selected_idx == 0 {
                    len - 1
                } else {
                    self.selected_idx - 1
                };
                cx.notify();
                cx.stop_propagation();
            }
            "down" if len > 0 => {
                self.selected_idx = (self.selected_idx + 1) % len;
                cx.notify();
                cx.stop_propagation();
            }
            "enter" => {
                self.execute_selected(window, cx);
                cx.stop_propagation();
            }
            "escape" => {
                AppStoreHandle::get(cx).update(cx, |s, cx| {
                    s.show_palette = false;
                    cx.notify();
                });
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

impl Render for CommandPalette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.needs_focus {
            self.needs_focus = false;
            let fh = self.input.read(cx).focus_handle(cx);
            window.focus(&fh, cx);
        }
        let c = Theme::active(cx).colors;
        let filtered = self.filtered_items(cx);
        let selected_idx = self.selected_idx.min(filtered.len().saturating_sub(1));
        let store_close = AppStoreHandle::get(cx);
        let self_ent = cx.entity().clone();

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .on_key_down(cx.listener(Self::on_key_down))
            .child(self.input.clone())
            .child(
                div()
                    .id("palette-list")
                    .max_h(px(360.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .children(filtered.into_iter().enumerate().map(|(idx, item)| {
                        let is_sel = idx == selected_idx;
                        let ent_exec = self_ent.clone();
                        let kind = item.kind;
                        div()
                            .id(SharedString::from(item.id))
                            .px_2p5()
                            .py_1p5()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(if is_sel {
                                c.accent_bg
                            } else {
                                gpui::Rgba::from(gpui::transparent_black())
                            })
                            .hover(|s| s.bg(c.surface_hover))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .on_click(move |_, window, cx| {
                                ent_exec.update(cx, |this, cx| {
                                    this.execute_kind(&kind, window, cx);
                                });
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon(
                                        item.icon,
                                        13.0,
                                        if is_sel { c.accent } else { c.text_muted },
                                    ))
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

        Modal::new("Command Palette (Ctrl+K)", px(540.0), px(460.0), body)
            .icon("command")
            .on_close(move |_, cx| {
                store_close.update(cx, |s, cx| {
                    s.show_palette = false;
                    cx.notify();
                });
            })
    }
}
