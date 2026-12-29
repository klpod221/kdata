// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use gpui::{
    div, px, App, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window,
};
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::badge::Badge;
use klpod221_ui::ui::button::Button;
use klpod221_ui::ui::size::ControlSize;

use crate::state::AppStoreHandle;

type ReopenQueryCb = Arc<dyn Fn(String, String, String, &mut Window, &mut App) + 'static>;

pub fn render_history_drawer(on_reopen: ReopenQueryCb, cx: &App) -> impl IntoElement {
    let c = Theme::active(cx).colors;
    let store = AppStoreHandle::get(cx);
    let entries = store.read(cx).history.clone();
    let store_clear = store.clone();
    let store_close = store.clone();

    div()
        .w(px(300.0))
        .h_full()
        .flex_shrink_0()
        .bg(c.bg_secondary)
        .border_l_1()
        .border_color(c.border_subtle)
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(36.0))
                .px_3()
                .border_b_1()
                .border_color(c.border_subtle)
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.text_primary)
                        .child("Query History"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::icon_only("hist-clear", "trash-2")
                                .size(ControlSize::Xs)
                                .on_click(move |_, cx| {
                                    store_clear.update(cx, |s, cx| s.clear_history(cx));
                                }),
                        )
                        .child(
                            Button::icon_only("hist-close", "x")
                                .size(ControlSize::Xs)
                                .on_click(move |_, cx| {
                                    store_close.update(cx, |s, cx| {
                                        s.show_history = false;
                                        cx.notify();
                                    });
                                }),
                        ),
                ),
        )
        .child(
            div()
                .id("hist-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_2()
                .flex()
                .flex_col()
                .gap_1p5()
                .children(entries.into_iter().map(|entry| {
                    let cb = on_reopen.clone();
                    let cid = entry.connection_id.clone();
                    let db = entry.database.clone();
                    let sql = entry.sql.clone();
                    let has_err = entry.error.is_some();

                    div()
                        .id(SharedString::from(format!("hist-item-{}", entry.id)))
                        .p_2()
                        .rounded_md()
                        .bg(c.bg_tertiary)
                        .border_1()
                        .border_color(c.border_subtle)
                        .cursor_pointer()
                        .hover(|s| s.bg(c.surface_hover))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .on_click(move |_ev, window, cx| {
                            cb(cid.clone(), db.clone(), sql.clone(), window, cx);
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(c.text_secondary)
                                        .child(entry.connection_name),
                                )
                                .child(Badge::new(if has_err {
                                    "ERR".to_string()
                                } else {
                                    format!("{} ms", entry.elapsed_ms)
                                }).xs()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(if has_err { c.btn_danger_text } else { c.text_muted })
                                .overflow_hidden()
                                .child(entry.sql.lines().take(2).collect::<Vec<_>>().join(" ")),
                        )
                })),
        )
}
