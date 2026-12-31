// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, App, FontWeight, IntoElement, ParentElement, Styled, Window,
};
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::button::Button;
use klpod221_ui::ui::size::ControlSize;

use crate::state::{ActiveModal, AppStoreHandle};

pub fn render_top_bar<T: Fn(&mut Window, &mut App) + 'static>(
    show_history: bool,
    on_new_query: T,
    cx: &App,
) -> impl IntoElement + use<T> {
    let c = Theme::active(cx).colors;
    let store = AppStoreHandle::get(cx);

    let store_conn = store.clone();
    let store_pal = store.clone();
    let store_hist = store.clone();
    let store_set = store.clone();

    div()
        .h(px(40.0))
        .min_h(px(40.0))
        .w_full()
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
                .gap_2p5()
                .child(img("images/logo.svg").w(px(22.0)).h(px(22.0)).rounded_md())
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.text_primary)
                        .child("KData"),
                )
                .child(
                    div()
                        .ml_2()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            Button::new("topbar-new-conn", "New Connection")
                                .icon("plus")
                                .size(ControlSize::Sm)
                                .on_click(move |_, cx| {
                                    store_conn.update(cx, |s, cx| {
                                        s.active_modal = ActiveModal::Connection(None);
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new("topbar-new-query", "New Query")
                                .icon("terminal")
                                .size(ControlSize::Sm)
                                .primary()
                                .on_click(on_new_query),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .child(
                    Button::new("topbar-palette", "Ctrl+K")
                        .icon("command")
                        .size(ControlSize::Sm)
                        .ghost()
                        .on_click(move |_, cx| {
                            store_pal.update(cx, |s, cx| {
                                s.show_palette = !s.show_palette;
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::new("topbar-history", "History")
                        .icon("history")
                        .size(ControlSize::Sm)
                        .ghost()
                        .when(show_history, |b| b.active(true))
                        .on_click(move |_, cx| {
                            store_hist.update(cx, |s, cx| {
                                s.show_history = !s.show_history;
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::icon_only("topbar-settings", "settings")
                        .size(ControlSize::Sm)
                        .on_click(move |_, cx| {
                            store_set.update(cx, |s, cx| {
                                s.active_modal = ActiveModal::Settings;
                                cx.notify();
                            });
                        }),
                ),
        )
}
