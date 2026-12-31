// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;
use std::sync::Arc;

use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AnyElement, App, ClipboardItem, ElementId, Entity, FontWeight, InteractiveElement,
    IntoElement, MouseButton, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    Window,
};
use kdata_core::models::{ConnectionConfig, EnvironmentTag, SchemaNode, SchemaNodeKind, TableTarget};
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::badge::Badge;
use klpod221_ui::ui::button::Button;
use klpod221_ui::ui::context_menu::{context_menu_store, ContextMenuItem};
use klpod221_ui::ui::icon::icon;
use klpod221_ui::ui::size::ControlSize;
use klpod221_ui::ui::text_input::TextInput;
use klpod221_ui::ui::toast::ToastKind;
use klpod221_ui::ui::tree_view::TreeNode;

use crate::state::{ActiveModal, AppStore, AppStoreHandle};

type OpenTableCb = Arc<dyn Fn(String, TableTarget, &mut Window, &mut App) + 'static>;
type NewQueryCb = Arc<dyn Fn(String, String, &mut Window, &mut App) + 'static>;

fn env_dot_color(tag: EnvironmentTag) -> gpui::Rgba {
    match tag {
        EnvironmentTag::Production => gpui::rgb(0xef4444),
        EnvironmentTag::Staging => gpui::rgb(0xf59e0b),
        EnvironmentTag::Dev => gpui::rgb(0x3b82f6),
        EnvironmentTag::Local => gpui::rgb(0x10b981),
    }
}

struct SchemaTreeCtx<'a> {
    conn_id: &'a str,
    filter: &'a str,
    expanded: &'a HashSet<String>,
    store: &'a Entity<AppStore>,
    on_open_table: &'a OpenTableCb,
    on_new_query: &'a NewQueryCb,
}

fn render_schema_nodes(
    ctx: &SchemaTreeCtx<'_>,
    nodes: &[SchemaNode],
    depth: usize,
    out: &mut Vec<AnyElement>,
) {
    for node in nodes {
        let key = format!("{}:{}", ctx.conn_id, node.id);
        let is_expanded = ctx.expanded.contains(&key);
        let matches_self =
            ctx.filter.is_empty() || node.label.to_ascii_lowercase().contains(ctx.filter);
        let has_matching_child = !ctx.filter.is_empty()
            && node.children.iter().any(|ch| {
                ch.label.to_ascii_lowercase().contains(ctx.filter)
                    || ch
                        .children
                        .iter()
                        .any(|g| g.label.to_ascii_lowercase().contains(ctx.filter))
            });

        if !matches_self && !has_matching_child {
            continue;
        }

        let expandable = !node.children.is_empty();
        let store_toggle = ctx.store.clone();
        let toggle_key = key.clone();
        let cid = ctx.conn_id.to_string();
        let on_open = ctx.on_open_table.clone();
        let target_opt = match node.kind {
            SchemaNodeKind::Table | SchemaNodeKind::View => Some(TableTarget {
                database: String::new(),
                schema: node.schema.clone(),
                table: node.label.clone(),
            }),
            _ => None,
        };

        let mut tree_node =
            TreeNode::new(ElementId::Name(SharedString::from(key)), node.label.clone())
                .depth(depth)
                .icon(node.kind.icon_name())
                .expandable(expandable)
                .expanded(is_expanded || has_matching_child)
                .on_toggle(move |_, cx| {
                    store_toggle.update(cx, |s, cx| {
                        if !s.expanded_nodes.remove(&toggle_key) {
                            s.expanded_nodes.insert(toggle_key.clone());
                        }
                        cx.notify();
                    });
                });

        if !node.detail.is_empty() {
            tree_node = tree_node.badge(node.detail.clone());
        }

        let ctx_target = target_opt.clone();
        let ctx_cid = ctx.conn_id.to_string();
        let ctx_open = ctx.on_open_table.clone();
        let ctx_q = ctx.on_new_query.clone();
        let ctx_store = ctx.store.clone();
        let ctx_name = node.label.clone();

        if let Some(target) = target_opt {
            tree_node = tree_node.on_double_click(move |window, cx| {
                on_open(cid.clone(), target.clone(), window, cx);
            });
        }

        if let Some(target_for_menu) = ctx_target {
            out.push(
                div()
                    .w_full()
                    .on_mouse_down(MouseButton::Right, move |ev, _w, cx| {
                        let t_open = target_for_menu.clone();
                        let t_db = target_for_menu.database.clone();
                        let cid_open = ctx_cid.clone();
                        let cid_q = ctx_cid.clone();
                        let name_copy = ctx_name.clone();
                        let open_cb = ctx_open.clone();
                        let q_cb = ctx_q.clone();
                        let s_toast = ctx_store.clone();
                        let items = vec![
                            ContextMenuItem::new("tbl-open", "Open Table Data", move |w, cx| {
                                open_cb(cid_open.clone(), t_open.clone(), w, cx);
                            })
                            .icon("layout-grid"),
                            ContextMenuItem::new("tbl-query", "New Query", move |w, cx| {
                                q_cb(cid_q.clone(), t_db.clone(), w, cx);
                            })
                            .icon("terminal"),
                            ContextMenuItem::new("tbl-copy", "Copy Name", move |_, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(name_copy.clone()));
                                s_toast.update(cx, |s, cx| {
                                    s.push_toast(
                                        ToastKind::Info,
                                        format!("Copied '{name_copy}'"),
                                        cx,
                                    );
                                });
                            })
                            .icon("copy")
                            .divider_before(),
                        ];
                        let pos = ev.position;
                        context_menu_store(cx).update(cx, |m, cx| m.show(pos, items, cx));
                        cx.stop_propagation();
                    })
                    .child(tree_node)
                    .into_any_element(),
            );
        } else {
            out.push(tree_node.into_any_element());
        }

        if expandable && (is_expanded || has_matching_child) {
            render_schema_nodes(ctx, &node.children, depth + 1, out);
        }
    }
}

pub fn render_sidebar(
    filter_input: &Entity<TextInput>,
    width: f32,
    on_open_table: OpenTableCb,
    on_new_query: NewQueryCb,
    cx: &App,
) -> impl IntoElement {
    let c = Theme::active(cx).colors;
    let store = AppStoreHandle::get(cx);
    let snap = store.read(cx);
    let filter = filter_input.read(cx).value().trim().to_ascii_lowercase();
    let connections: Vec<ConnectionConfig> = snap.connections.clone();
    let expanded = snap.expanded_nodes.clone();
    let active_ids: HashSet<String> = snap.active_drivers.keys().cloned().collect();
    let connecting_ids = snap.connecting_ids.clone();
    let schema_trees = snap.schema_trees.clone();

    let mut rows: Vec<AnyElement> = Vec::new();
    for conn in connections {
        let is_connected = active_ids.contains(&conn.id);
        let is_connecting = connecting_ids.contains(&conn.id);
        let conn_key = format!("conn:{}", conn.id);
        let is_expanded = expanded.contains(&conn_key);

        let store_toggle = store.clone();
        let store_edit = store.clone();
        let store_refresh = store.clone();
        let store_del = store.clone();
        let cid_toggle = conn.id.clone();
        let cid_refresh = conn.id.clone();
        let cid_del = conn.id.clone();
        let cid_query = conn.id.clone();
        let conn_for_edit = conn.clone();
        let conn_db = conn.database.clone();
        let on_q = on_new_query.clone();

        let store_disc = store.clone();
        let cid_disc = conn.id.clone();
        let cid_ctx_conn = conn.id.clone();
        let cid_ctx_q = conn.id.clone();
        let cid_ctx_ref = conn.id.clone();
        let cid_ctx_del = conn.id.clone();
        let conn_db_ctx = conn.database.clone();
        let conn_for_ctx_edit = conn.clone();
        let s_ctx_conn = store.clone();
        let s_ctx_disc = store_disc.clone();
        let s_ctx_ref = store_refresh.clone();
        let s_ctx_edit = store_edit.clone();
        let s_ctx_del = store_del.clone();
        let on_q_ctx = on_new_query.clone();

        let status_dot = if is_connected {
            env_dot_color(conn.env_tag)
        } else if is_connecting {
            c.accent
        } else {
            c.text_dim
        };

        rows.push(
            div()
                .w_full()
                .px_2()
                .py_1()
                .rounded_md()
                .hover(|s| s.bg(c.surface_hover))
                .flex()
                .items_center()
                .justify_between()
                .gap_1()
                .on_mouse_down(MouseButton::Right, move |ev, _w, cx| {
                    let mut items = Vec::new();
                    if is_connected {
                        let s_d = s_ctx_disc.clone();
                        let cid_d = cid_ctx_conn.clone();
                        items.push(
                            ContextMenuItem::new("conn-ctx-disc", "Disconnect", move |_, cx| {
                                s_d.update(cx, |s, cx| s.disconnect_connection(&cid_d, cx));
                            })
                            .icon("unplug"),
                        );
                        let s_r = s_ctx_ref.clone();
                        let cid_r = cid_ctx_ref.clone();
                        items.push(
                            ContextMenuItem::new("conn-ctx-ref", "Refresh Schema", move |_, cx| {
                                s_r.update(cx, |s, cx| s.refresh_schema(cid_r.clone(), cx));
                            })
                            .icon("refresh-cw"),
                        );
                    } else {
                        let s_c = s_ctx_conn.clone();
                        let cid_c = cid_ctx_conn.clone();
                        items.push(
                            ContextMenuItem::new("conn-ctx-conn", "Connect", move |_, cx| {
                                s_c.update(cx, |s, cx| s.connect_connection(cid_c.clone(), cx));
                            })
                            .icon("plug"),
                        );
                    }
                    let q_cb = on_q_ctx.clone();
                    let q_cid = cid_ctx_q.clone();
                    let q_db = conn_db_ctx.clone();
                    items.push(
                        ContextMenuItem::new("conn-ctx-q", "New Query", move |w, cx| {
                            q_cb(q_cid.clone(), q_db.clone(), w, cx);
                        })
                        .icon("terminal"),
                    );
                    let s_e = s_ctx_edit.clone();
                    let cfg_e = conn_for_ctx_edit.clone();
                    items.push(
                        ContextMenuItem::new("conn-ctx-edit", "Edit Connection", move |_, cx| {
                            s_e.update(cx, |s, cx| {
                                s.active_modal =
                                    ActiveModal::Connection(Some(Box::new(cfg_e.clone())));
                                cx.notify();
                            });
                        })
                        .icon("pencil")
                        .divider_before(),
                    );
                    let s_del = s_ctx_del.clone();
                    let cid_del = cid_ctx_del.clone();
                    items.push(
                        ContextMenuItem::new("conn-ctx-del", "Delete Connection", move |_, cx| {
                            s_del.update(cx, |s, cx| s.delete_connection(&cid_del, cx));
                        })
                        .icon("trash-2")
                        .danger(true),
                    );
                    let pos = ev.position;
                    context_menu_store(cx).update(cx, |m, cx| m.show(pos, items, cx));
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .id(SharedString::from(format!("conn-row-{}", conn.id)))
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .cursor_pointer()
                        .on_click(move |_ev, _window, cx| {
                            store_toggle.update(cx, |s, cx| {
                                if !s.active_drivers.contains_key(&cid_toggle) {
                                    s.connect_connection(cid_toggle.clone(), cx);
                                } else {
                                    let k = format!("conn:{cid_toggle}");
                                    if !s.expanded_nodes.remove(&k) {
                                        s.expanded_nodes.insert(k);
                                    }
                                    cx.notify();
                                }
                            });
                        })
                        .child(
                            div()
                                .w(px(7.0))
                                .h(px(7.0))
                                .rounded_full()
                                .flex_shrink_0()
                                .bg(status_dot),
                        )
                        .child(Badge::new(conn.engine.short_badge()).xs())
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if is_connected {
                                    c.text_primary
                                } else {
                                    c.text_secondary
                                })
                                .child(conn.name.clone()),
                        ),
                )
                .child(
                    Button::icon_only(
                        SharedString::from(format!("conn-q-{}", conn.id)),
                        "terminal",
                    )
                    .size(ControlSize::Xs)
                    .on_click(move |window, cx| {
                        on_q(cid_query.clone(), conn_db.clone(), window, cx);
                    }),
                )
                .into_any_element(),
        );

        let _ = (store_edit, store_refresh, store_del, store_disc, cid_refresh, cid_del, cid_disc, conn_for_edit);

        if is_connected && is_expanded
            && let Some(tree) = schema_trees.get(&conn.id)
        {
            let ctx = SchemaTreeCtx {
                conn_id: &conn.id,
                filter: &filter,
                expanded: &expanded,
                store: &store,
                on_open_table: &on_open_table,
                on_new_query: &on_new_query,
            };
            render_schema_nodes(&ctx, tree, 1, &mut rows);
        }
    }

    let is_empty = rows.is_empty();
    let store_add = store.clone();
    let store_hdr_add = store.clone();

    div()
        .w(px(width))
        .min_w(px(200.0))
        .max_w(px(460.0))
        .h_full()
        .flex_shrink_0()
        .bg(c.bg_secondary)
        .flex()
        .flex_col()
        .child(
            div()
                .p_2()
                .border_b_1()
                .border_color(c.border_subtle)
                .flex()
                .items_center()
                .gap_1p5()
                .child(div().flex_1().min_w_0().child(filter_input.clone()))
                .child(
                    Button::icon_only("sidebar-header-add", "plus")
                        .size(ControlSize::Xs)
                        .on_click(move |_, cx| {
                            store_hdr_add.update(cx, |s, cx| {
                                s.active_modal = ActiveModal::Connection(None);
                                cx.notify();
                            });
                        }),
                ),
        )
        .child(
            div()
                .id("kdata-sidebar-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_1p5()
                .flex()
                .flex_col()
                .gap_0p5()
                .when(is_empty, |el| {
                    el.child(
                        div()
                            .p_4()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_2()
                            .child(icon("database", 24.0, c.text_dim))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_muted)
                                    .child("No connections yet"),
                            )
                            .child(
                                Button::new("sidebar-add-conn", "Add Connection")
                                    .icon("plus")
                                    .size(ControlSize::Sm)
                                    .primary()
                                    .on_click(move |_, cx| {
                                        store_add.update(cx, |s, cx| {
                                            s.active_modal = ActiveModal::Connection(None);
                                            cx.notify();
                                        });
                                    }),
                            ),
                    )
                })
                .children(rows),
        )
}
