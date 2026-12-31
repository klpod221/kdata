// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui::{
    div, img, px, App, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window,
};
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::button::Button;
use klpod221_ui::ui::icon::icon;

use crate::state::{ActiveModal, AppStoreHandle};

pub struct TopBarTab {
    pub id: String,
    pub title: String,
    pub icon_name: &'static str,
    pub active: bool,
}

type TabActionCb = Rc<dyn Fn(String, &mut Window, &mut App) + 'static>;
type NewQueryCb = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

pub struct TopBarCallbacks {
    pub on_select_tab: TabActionCb,
    pub on_close_tab: TabActionCb,
    pub on_new_query: NewQueryCb,
}

pub fn render_top_bar(
    sidebar_open: bool,
    show_history: bool,
    tabs: Vec<TopBarTab>,
    callbacks: TopBarCallbacks,
    cx: &App,
) -> impl IntoElement {
    let c = Theme::active(cx).colors;
    let store = AppStoreHandle::get(cx);

    let store_sb = store.clone();
    let store_conn = store.clone();
    let store_pal = store.clone();
    let store_hist = store.clone();
    let store_set = store.clone();
    let on_new_q_btn = callbacks.on_new_query.clone();
    let on_new_q_dbl = callbacks.on_new_query;

    div()
        .h(px(36.0))
        .min_h(px(36.0))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .bg(c.bg_primary)
        .border_b_1()
        .border_color(c.border_subtle)
        // Left: sidebar toggle + logo
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .px_2()
                .flex_shrink_0()
                .child(
                    Button::icon_only("topbar-sidebar-toggle", "menu")
                        .xs()
                        .active(sidebar_open)
                        .on_click(move |_, cx| {
                            store_sb.update(cx, |s, cx| s.toggle_sidebar(cx));
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_1()
                        .child(img("images/logo_256.png").w(px(20.0)).h(px(20.0)))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(c.text_primary)
                                .child("KData"),
                        ),
                ),
        )
        // Center: workspace tabs + new query button
        .child(
            div()
                .id("topbar-tabs-scroll")
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .overflow_x_scroll()
                .on_mouse_down(MouseButton::Left, move |ev, window, cx| {
                    if ev.click_count >= 2 {
                        (on_new_q_dbl)(window, cx);
                        cx.stop_propagation();
                    }
                })
                .children(tabs.into_iter().map(|tab| {
                    let tid = tab.id;
                    let is_active = tab.active;
                    let on_sel = callbacks.on_select_tab.clone();
                    let on_cls = callbacks.on_close_tab.clone();
                    let id_sel = tid.clone();
                    let id_cls = tid.clone();

                    div()
                        .id(SharedString::from(format!("ws-tab-{tid}")))
                        .h(px(26.0))
                        .max_w(px(210.0))
                        .flex_shrink_0()
                        .px_2()
                        .rounded_md()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .cursor_pointer()
                        .bg(if is_active {
                            c.bg_secondary
                        } else {
                            gpui::Rgba::from(gpui::transparent_black())
                        })
                        .border_1()
                        .border_color(if is_active {
                            c.border_strong
                        } else {
                            gpui::Rgba::from(gpui::transparent_black())
                        })
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            (on_sel)(id_sel.clone(), window, cx);
                            cx.stop_propagation();
                        })
                        .child(icon(
                            tab.icon_name,
                            12.0,
                            if is_active { c.accent } else { c.text_muted },
                        ))
                        .child(
                            div()
                                .text_xs()
                                .truncate()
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
                                .child(tab.title),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("ws-tab-x-{tid}")))
                                .p_0p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .hover(|s| s.bg(c.ghost_hover))
                                .child(icon("x", 11.0, c.text_dim))
                                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                    (on_cls)(id_cls.clone(), window, cx);
                                    cx.stop_propagation();
                                }),
                        )
                }))
                .child(
                    Button::icon_only("topbar-new-query", "plus")
                        .xs()
                        .on_click(move |window, cx| {
                            (on_new_q_btn)(window, cx);
                        }),
                ),
        )
        // Right: actions
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .flex_shrink_0()
                .child(
                    Button::new("topbar-new-conn", "Connect")
                        .icon("plus")
                        .xs()
                        .on_click(move |_, cx| {
                            store_conn.update(cx, |s, cx| {
                                s.active_modal = ActiveModal::Connection(None);
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::icon_only("topbar-palette", "search")
                        .xs()
                        .on_click(move |_, cx| {
                            store_pal.update(cx, |s, cx| {
                                s.show_palette = !s.show_palette;
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::icon_only("topbar-history", "history")
                        .xs()
                        .active(show_history)
                        .on_click(move |_, cx| {
                            store_hist.update(cx, |s, cx| {
                                s.show_history = !s.show_history;
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::icon_only("topbar-settings", "settings")
                        .xs()
                        .on_click(move |_, cx| {
                            store_set.update(cx, |s, cx| {
                                s.active_modal = ActiveModal::Settings;
                                cx.notify();
                            });
                        }),
                ),
        )
}
