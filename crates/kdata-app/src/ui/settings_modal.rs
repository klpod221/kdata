// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, AnyElement, Context, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Render, StatefulInteractiveElement, Styled, Window,
};
use kdata_core::models::{DEFAULT_ACCENT_HEX_DARK, DEFAULT_ACCENT_HEX_LIGHT};
use klpod221_ui::theme::{Theme, ThemeColors};
use klpod221_ui::ui::badge::Badge;
use klpod221_ui::ui::button::Button;
use klpod221_ui::ui::card::{divider, Card, SectionHeader, SettingRow};
use klpod221_ui::ui::color_picker::{parse_hex_color, ColorPicker};
use klpod221_ui::ui::form::toggle_switch;
use klpod221_ui::ui::icon::icon;
use klpod221_ui::ui::kbd::Kbd;
use klpod221_ui::ui::list_row::ListRow;
use klpod221_ui::ui::modal::Modal;
use klpod221_ui::ui::size::ControlSize;
use klpod221_ui::ui::tabs::{TabItem, Tabs};

use crate::state::{ActiveModal, AppStoreHandle, UpdateState};

// Sponsor brand accents (preserved across themes, matching KReq).
const PINK_BG: u32 = 0xec48991a;
const PINK_BG_HOVER: u32 = 0xec489933;
const PINK_BORDER: u32 = 0xec48994d;
const PINK_BORDER_HOVER: u32 = 0xec489999;
const PINK_TEXT: u32 = 0xf472b6;
const PINK_TEXT_LIGHT: u32 = 0xdb2777;

const AMBER_BG: u32 = 0xf59e0b1a;
const AMBER_BG_HOVER: u32 = 0xf59e0b33;
const AMBER_BORDER: u32 = 0xf59e0b4d;
const AMBER_BORDER_HOVER: u32 = 0xf59e0b99;
const AMBER_TEXT: u32 = 0xfbbf24;
const AMBER_TEXT_LIGHT: u32 = 0xd97706;

const ROSE_TEXT: u32 = 0xfb7185;
const ROSE_TEXT_LIGHT: u32 = 0xe11d48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Appearance,
    Query,
    Shortcuts,
    About,
}

pub struct SettingsModal {
    tab: SettingsTab,
}

impl SettingsModal {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            tab: SettingsTab::Appearance,
        }
    }
}

fn info_link_row(
    left_icon: &'static str,
    label: &'static str,
    value: &'static str,
    url: &'static str,
    c: ThemeColors,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .text_xs()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_color(c.text_muted)
                .child(icon(left_icon, 14.0, c.text_muted))
                .child(label),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .cursor_pointer()
                .text_color(c.text_secondary)
                .font_weight(FontWeight::MEDIUM)
                .hover(move |s| s.text_color(c.text_primary))
                .child(value)
                .child(icon("external-link", 12.0, c.text_dim))
                .on_mouse_down(MouseButton::Left, move |_, _, _| {
                    let _ = open::that(url);
                }),
        )
}

impl Render for SettingsModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let is_light = theme.is_light;
        let store = AppStoreHandle::get(cx);
        let (settings, update_state, update_info, update_msg) = {
            let s = store.read(cx);
            (
                s.settings.clone(),
                s.update_state,
                s.update_info.clone(),
                s.update_message.clone(),
            )
        };
        let active_tab = self.tab;

        let self_ent = cx.entity().clone();
        let nav_item =
            |id: &'static str, label: &'static str, icon_name: &'static str, tab: SettingsTab| {
                let ent = self_ent.clone();
                TabItem::new(id, label)
                    .icon(icon_name)
                    .active(active_tab == tab)
                    .on_click(move |_, cx| {
                        ent.update(cx, |this, cx| {
                            this.tab = tab;
                            cx.notify();
                        });
                    })
            };

        let sidebar = div()
            .w(px(200.0))
            .flex_shrink_0()
            .h_full()
            .p_3()
            .bg(c.bg_secondary)
            .border_r_1()
            .border_color(c.border_subtle)
            .child(
                Tabs::vertical()
                    .item(nav_item(
                        "set-nav-appearance",
                        "Appearance",
                        "palette",
                        SettingsTab::Appearance,
                    ))
                    .item(nav_item(
                        "set-nav-query",
                        "Query & Data",
                        "database",
                        SettingsTab::Query,
                    ))
                    .item(nav_item(
                        "set-nav-shortcuts",
                        "Shortcuts",
                        "keyboard",
                        SettingsTab::Shortcuts,
                    ))
                    .divider()
                    .item(nav_item(
                        "set-nav-about",
                        "About",
                        "info",
                        SettingsTab::About,
                    )),
            );

        let content: AnyElement = match active_tab {
            SettingsTab::Appearance => {
                let s_toggle = store.clone();
                let s_color = store.clone();
                let s_reset = store.clone();
                let default_hex = if is_light {
                    DEFAULT_ACCENT_HEX_LIGHT
                } else {
                    DEFAULT_ACCENT_HEX_DARK
                };
                let accent = if settings.accent_hex == 0 {
                    default_hex
                } else {
                    settings.accent_hex
                };
                let current_hex = format!("#{:06x}", accent);

                div()
                    .id("settings-appearance-scroll")
                    .flex_1()
                    .w_full()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        SectionHeader::new("Appearance")
                            .icon("palette")
                            .description("Customize color mode and accent palette across KData."),
                    )
                    .child(
                        Card::new()
                            .child(
                                SettingRow::new("Light Mode")
                                    .description(
                                        "Switch between calm dark and crisp light palettes.",
                                    )
                                    .control(toggle_switch(
                                        "set-light-toggle",
                                        is_light,
                                        move |_, cx| {
                                            s_toggle.update(cx, |s, cx| s.toggle_theme(cx));
                                        },
                                    )),
                            )
                            .child(divider(cx))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(c.text_primary)
                                                            .child("Accent Color"),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(c.text_muted)
                                                            .child(
                                                                "Derived from the KData logo (Violet default).",
                                                            ),
                                                    ),
                                            )
                                            .child(
                                                Button::new("set-accent-violet", "Reset Violet")
                                                    .xs()
                                                    .on_click(move |_, cx| {
                                                        s_reset.update(cx, |s, cx| {
                                                            s.update_accent(default_hex, cx);
                                                        });
                                                    }),
                                            ),
                                    )
                                    .child(ColorPicker::new(current_hex, move |hex, _, cx| {
                                        if let Some(val) = parse_hex_color(&hex) {
                                            s_color.update(cx, |s, cx| {
                                                s.update_accent(val, cx);
                                            });
                                        }
                                    })),
                            ),
                    )
                    .into_any_element()
            }
            SettingsTab::Query => {
                let page_size = settings.page_size;
                let s_p50 = store.clone();
                let s_p100 = store.clone();
                let s_p500 = store.clone();

                div()
                    .id("settings-query-scroll")
                    .flex_1()
                    .w_full()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        SectionHeader::new("Query & Data")
                            .icon("database")
                            .description("Configure default pagination and safety behavior."),
                    )
                    .child(
                        Card::new()
                            .child(
                                SettingRow::new("Default Table Page Size")
                                    .description("Rows fetched per page in the Data Grid.")
                                    .control(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                Button::new("ps-50", "50 rows")
                                                    .size(ControlSize::Xs)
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
                                                    .size(ControlSize::Xs)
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
                                                    .size(ControlSize::Xs)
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
                            .child(divider(cx))
                            .child(
                                SettingRow::new("Production Safety Guard")
                                    .description(
                                        "Prompts before DROP, TRUNCATE, or unscoped UPDATE/DELETE statements.",
                                    )
                                    .control(Badge::new("Always On").accent()),
                            ),
                    )
                    .into_any_element()
            }
            SettingsTab::Shortcuts => {
                let shortcuts = [
                    ("Command Palette", "Ctrl+K"),
                    ("New Query Tab", "Ctrl+N"),
                    ("Run Query", "Ctrl+Enter"),
                    ("Format SQL", "Ctrl+Shift+F"),
                    ("Code Autocomplete", "Ctrl+Space"),
                    ("Close Active Tab", "Ctrl+W"),
                    ("Toggle History Drawer", "Ctrl+H"),
                    ("Open Settings", "Ctrl+,"),
                ];

                div()
                    .id("settings-shortcuts-scroll")
                    .flex_1()
                    .w_full()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        SectionHeader::new("Keyboard Shortcuts")
                            .icon("keyboard")
                            .description("Navigate connections, tabs, and queries quickly."),
                    )
                    .child(Card::new().children(shortcuts.into_iter().enumerate().map(
                        |(idx, (label, keys))| {
                            div()
                                .flex()
                                .flex_col()
                                .when(idx > 0, |el| el.child(divider(cx)))
                                .child(ListRow::new(label).trailing(Kbd::new(keys)))
                        },
                    )))
                    .into_any_element()
            }
            SettingsTab::About => {
                let s_chk = store.clone();
                let checking = update_state == UpdateState::Checking;
                let pink_text = rgb(if is_light { PINK_TEXT_LIGHT } else { PINK_TEXT });
                let amber_text = rgb(if is_light { AMBER_TEXT_LIGHT } else { AMBER_TEXT });
                let rose_text = rgb(if is_light { ROSE_TEXT_LIGHT } else { ROSE_TEXT });

                div()
                    .id("about-scroll")
                    .flex_1()
                    .w_full()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .pt_1()
                            .pb_1()
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(img("images/logo_256.png").size(px(80.0)).mb_2p5())
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(c.text_primary)
                                    .child("KData"),
                            )
                            .child(
                                div()
                                    .mt_1p5()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap_2()
                                    .child(Badge::new(concat!("v", env!("CARGO_PKG_VERSION"))).accent())
                                    .child(Badge::new(env!("CARGO_PKG_LICENSE"))),
                            )
                            .child(
                                div()
                                    .mt_2()
                                    .max_w(px(360.0))
                                    .text_xs()
                                    .text_color(c.text_muted)
                                    .text_center()
                                    .child("Pure-Rust multi-engine database client built with GPUI"),
                            )
                            .child(
                                div()
                                    .mt_2p5()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap_2()
                                    .child(
                                        Button::new(
                                            "about-check-updates",
                                            if checking {
                                                "Checking..."
                                            } else {
                                                "Check for Updates"
                                            },
                                        )
                                        .xs()
                                        .icon("refresh-cw")
                                        .on_click(move |_, cx| {
                                            s_chk.update(cx, |s, cx| {
                                                s.check_for_updates(false, cx);
                                            });
                                        }),
                                    )
                                    .when_some(
                                        update_info.filter(|u| u.available),
                                        |el, upd| {
                                            let url = upd.release_url;
                                            el.child(
                                                Button::new(
                                                    "about-open-update",
                                                    format!("Download v{}", upd.latest_version),
                                                )
                                                .xs()
                                                .primary()
                                                .icon("download")
                                                .on_click(move |_, _| {
                                                    let _ = open::that(&url);
                                                }),
                                            )
                                        },
                                    ),
                            )
                            .when(!update_msg.is_empty(), |el| {
                                el.child(
                                    div()
                                        .mt_1p5()
                                        .text_xs()
                                        .text_color(c.text_dim)
                                        .child(update_msg),
                                )
                            }),
                    )
                    .child(
                        div()
                            .rounded_xl()
                            .border_1()
                            .border_color(c.border_subtle)
                            .bg(c.bg_tertiary)
                            .p_3p5()
                            .flex()
                            .flex_col()
                            .gap_2p5()
                            .child(info_link_row(
                                "user",
                                "Author",
                                "Bùi Thanh Xuân (klpod221)",
                                "https://klpod221.com",
                                c,
                            ))
                            .child(divider(cx))
                            .child(info_link_row(
                                "github",
                                "Repository",
                                "klpod221/kdata",
                                "https://github.com/klpod221/kdata",
                                c,
                            )),
                    )
                    .child(
                        div()
                            .rounded_xl()
                            .border_1()
                            .border_color(c.border_subtle)
                            .bg(c.bg_secondary)
                            .p_4()
                            .flex()
                            .flex_col()
                            .gap_2p5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon("heart", 16.0, rose_text))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(c.text_primary)
                                            .child("Support KData"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_muted)
                                    .child("If KData improves your daily database workflow, consider sponsoring to support continuous updates and new features."),
                            )
                            .child(
                                div()
                                    .pt_1()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .px_3p5()
                                            .py_2p5()
                                            .rounded_lg()
                                            .border_1()
                                            .border_color(rgba(PINK_BORDER))
                                            .bg(rgba(PINK_BG))
                                            .hover(|s| {
                                                s.bg(rgba(PINK_BG_HOVER))
                                                    .border_color(rgba(PINK_BORDER_HOVER))
                                            })
                                            .cursor_pointer()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(c.text_primary)
                                            .on_mouse_down(MouseButton::Left, |_, _, _| {
                                                let _ =
                                                    open::that("https://github.com/sponsors/klpod221");
                                            })
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(icon("github", 15.0, pink_text))
                                                    .child("GitHub Sponsors"),
                                            )
                                            .child(icon("external-link", 12.0, pink_text)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .px_3p5()
                                            .py_2p5()
                                            .rounded_lg()
                                            .border_1()
                                            .border_color(rgba(AMBER_BORDER))
                                            .bg(rgba(AMBER_BG))
                                            .hover(|s| {
                                                s.bg(rgba(AMBER_BG_HOVER))
                                                    .border_color(rgba(AMBER_BORDER_HOVER))
                                            })
                                            .cursor_pointer()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(c.text_primary)
                                            .on_mouse_down(MouseButton::Left, |_, _, _| {
                                                let _ =
                                                    open::that("https://www.buymeacoffee.com/klpod221");
                                            })
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(icon("coffee", 15.0, amber_text))
                                                    .child("Buy Me a Coffee"),
                                            )
                                            .child(icon("external-link", 12.0, amber_text)),
                                    ),
                            ),
                    )
                    .into_any_element()
            }
        };

        let s_close = store;
        let body = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .child(sidebar)
            .child(content);

        Modal::new("Settings", px(780.0), px(540.0), body)
            .icon("settings")
            .fixed_height()
            .on_close(move |_, cx| {
                s_close.update(cx, |s, cx| {
                    s.active_modal = ActiveModal::None;
                    cx.notify();
                });
            })
    }
}
