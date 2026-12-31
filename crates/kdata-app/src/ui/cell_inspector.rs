// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, App, ClipboardItem, FontWeight, IntoElement, ParentElement, Styled, Window,
};
use kdata_core::models::ForeignKeyInfo;
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::badge::Badge;
use klpod221_ui::ui::button::Button;
use klpod221_ui::ui::size::ControlSize;

#[derive(Debug, Clone)]
pub struct InspectedCell {
    pub column: String,
    pub value: Option<String>,
    pub fk: Option<ForeignKeyInfo>,
}

fn format_pretty_json(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if !(trimmed.starts_with('{') || trimmed.starts_with('[')) {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(trimmed).ok()?;
    serde_json::to_string_pretty(&val).ok()
}

fn format_timestamp_hint(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(trimmed) {
        return Some(format!(
            "UTC: {}\nLocal: {}",
            dt.with_timezone(&chrono::Utc).format("%Y-%m-%d %H:%M:%S UTC"),
            dt.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S %Z")
        ));
    }
    None
}

fn hex_preview(raw: &str) -> String {
    raw.as_bytes()
        .iter()
        .take(64)
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

pub type FkJumpHandler = Box<dyn Fn(ForeignKeyInfo, String, &mut Window, &mut App) + 'static>;

pub fn render_cell_inspector(
    cell: &InspectedCell,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    on_jump_fk: Option<FkJumpHandler>,
    cx: &App,
) -> impl IntoElement {
    let c = Theme::active(cx).colors;
    let raw_opt = cell.value.clone();
    let display = raw_opt.clone().unwrap_or_else(|| "NULL".to_string());
    let pretty_json = raw_opt.as_deref().and_then(format_pretty_json);
    let ts_hint = raw_opt.as_deref().and_then(format_timestamp_hint);
    let hex = raw_opt.as_deref().map(hex_preview);
    let is_null = raw_opt.is_none();
    let copy_val = display.clone();

    let raw_len = raw_opt
        .as_ref()
        .map(|s| format!("{} chars · {} B", s.chars().count(), s.len()));
    let fk_section = match (&cell.fk, &raw_opt, on_jump_fk) {
        (Some(fk), Some(val), Some(cb)) => {
            let fk_c = fk.clone();
            let val_c = val.clone();
            Some(
                Button::new("insp-fk-jump", format!("Jump → {}.{}", fk.ref_table, fk.ref_col))
                    .icon("external-link")
                    .size(ControlSize::Xs)
                    .primary()
                    .on_click(move |w, cx| cb(fk_c.clone(), val_c.clone(), w, cx)),
            )
        }
        _ => None,
    };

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
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c.text_primary)
                                .child("Cell Inspector"),
                        )
                        .child(Badge::new(cell.column.clone()).xs()),
                )
                .child(
                    Button::icon_only("insp-close", "x")
                        .size(ControlSize::Xs)
                        .on_click(on_close),
                ),
        )
        .child(
            div()
                .p_3()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_3()
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("insp-copy", "Copy")
                                .icon("copy")
                                .size(ControlSize::Xs)
                                .on_click(move |_, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        copy_val.clone(),
                                    ));
                                }),
                        )
                        .when_some(raw_len, |el, info| el.child(Badge::new(info).xs()))
                        .when_some(fk_section, |el, btn| el.child(btn)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c.text_secondary)
                                .child(if pretty_json.is_some() {
                                    "JSON (Formatted)"
                                } else {
                                    "Value"
                                }),
                        )
                        .child(
                            div()
                                .p_2()
                                .rounded_md()
                                .bg(c.bg_tertiary)
                                .border_1()
                                .border_color(c.border_subtle)
                                .font_family("FiraCode Nerd Font")
                                .text_xs()
                                .text_color(if is_null { c.text_dim } else { c.text_primary })
                                .overflow_hidden()
                                .child(pretty_json.unwrap_or(display)),
                        ),
                )
                .when_some(ts_hint, |el, hint| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.text_secondary)
                                    .child("Timestamp"),
                            )
                            .child(
                                div()
                                    .p_2()
                                    .rounded_md()
                                    .bg(c.bg_tertiary)
                                    .border_1()
                                    .border_color(c.border_subtle)
                                    .font_family("FiraCode Nerd Font")
                                    .text_xs()
                                    .text_color(c.text_secondary)
                                    .child(hint),
                            ),
                    )
                })
                .when_some(hex, |el, h| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.text_secondary)
                                    .child("Hex Preview (first 64 bytes)"),
                            )
                            .child(
                                div()
                                    .p_2()
                                    .rounded_md()
                                    .bg(c.bg_tertiary)
                                    .border_1()
                                    .border_color(c.border_subtle)
                                    .font_family("FiraCode Nerd Font")
                                    .text_xs()
                                    .text_color(c.text_muted)
                                    .child(h),
                            ),
                    )
                }),
        )
}
