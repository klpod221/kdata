// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{div, px, App, FontWeight, IntoElement, ParentElement, Styled};
use kdata_core::models::{DEFAULT_ACCENT_HEX_DARK, DEFAULT_ACCENT_HEX_LIGHT};
use klpod221_gpui::apply_theme;
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::button::Button;
use klpod221_ui::ui::modal::Modal;
use klpod221_ui::ui::size::ControlSize;

use crate::state::{ActiveModal, AppStoreHandle};

pub fn render_settings_modal(cx: &App) -> impl IntoElement {
    let c = Theme::active(cx).colors;
    let store = AppStoreHandle::get(cx);
    let snap = store.read(cx);
    let is_light = snap.settings.theme_mode == "light";
    let page_size = snap.settings.page_size;
    let update_msg = snap.update_message.clone();

    let s_dark = store.clone();
    let s_light = store.clone();
    let s_p50 = store.clone();
    let s_p100 = store.clone();
    let s_p500 = store.clone();
    let s_upd = store.clone();
    let s_close = store.clone();

    let body = div()
        .flex()
        .flex_col()
        .gap_4()
        // Theme
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.text_primary)
                        .child("Appearance"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("set-dark", "Dark")
                                .size(ControlSize::Sm)
                                .active(!is_light)
                                .on_click(move |_, cx| {
                                    s_dark.update(cx, |s, cx| {
                                        let mut next = s.settings.clone();
                                        next.theme_mode = "dark".to_string();
                                        next.accent_hex = DEFAULT_ACCENT_HEX_DARK;
                                        s.save_settings(next, cx);
                                        apply_theme(cx, false, DEFAULT_ACCENT_HEX_DARK);
                                    });
                                }),
                        )
                        .child(
                            Button::new("set-light", "Light")
                                .size(ControlSize::Sm)
                                .active(is_light)
                                .on_click(move |_, cx| {
                                    s_light.update(cx, |s, cx| {
                                        let mut next = s.settings.clone();
                                        next.theme_mode = "light".to_string();
                                        next.accent_hex = DEFAULT_ACCENT_HEX_LIGHT;
                                        s.save_settings(next, cx);
                                        apply_theme(cx, true, DEFAULT_ACCENT_HEX_LIGHT);
                                    });
                                }),
                        ),
                ),
        )
        // Page size
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.text_primary)
                        .child("Default Table Page Size"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("ps-50", "50 rows")
                                .size(ControlSize::Sm)
                                .active(page_size == 50)
                                .on_click(move |_, cx| {
                                    s_p50.update(cx, |s, cx| {
                                        let mut next = s.settings.clone();
                                        next.page_size = 50;
                                        s.save_settings(next, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("ps-100", "100 rows")
                                .size(ControlSize::Sm)
                                .active(page_size == 100)
                                .on_click(move |_, cx| {
                                    s_p100.update(cx, |s, cx| {
                                        let mut next = s.settings.clone();
                                        next.page_size = 100;
                                        s.save_settings(next, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("ps-500", "500 rows")
                                .size(ControlSize::Sm)
                                .active(page_size == 500)
                                .on_click(move |_, cx| {
                                    s_p500.update(cx, |s, cx| {
                                        let mut next = s.settings.clone();
                                        next.page_size = 500;
                                        s.save_settings(next, cx);
                                    });
                                }),
                        ),
                ),
        )
        // About
        .child(
            div()
                .pt_3()
                .border_t_1()
                .border_color(c.border_subtle)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.text_primary)
                        .child(format!("KData v{}", env!("CARGO_PKG_VERSION"))),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(c.text_muted)
                        .child("Pure-Rust GPUI database client powered by klpod221-kit."),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("set-check-upd", "Check for Updates")
                                .icon("refresh-cw")
                                .size(ControlSize::Sm)
                                .on_click(move |_, cx| {
                                    s_upd.update(cx, |s, cx| s.check_for_updates(false, cx));
                                }),
                        )
                        .child(
                            Button::new("set-github", "GitHub")
                                .icon("github")
                                .size(ControlSize::Sm)
                                .ghost()
                                .on_click(|_, _| {
                                    let _ = open::that("https://github.com/klpod221/kdata");
                                }),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(c.text_secondary)
                        .child(update_msg),
                ),
        );

    Modal::new("Settings", px(460.0), px(520.0), body)
        .icon("settings")
        .on_close(move |_, cx| {
            s_close.update(cx, |s, cx| {
                s.active_modal = ActiveModal::None;
                cx.notify();
            });
        })
}
