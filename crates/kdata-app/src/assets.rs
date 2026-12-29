// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

/// KData-specific assets (logo). Standard Lucide SVG icons are served by
/// `klpod221_ui::UiKitAssets` via `CompositeAssetSource`.
pub struct KDataAssets;

pub const LOGO_SVG: &[u8] = include_bytes!("../../../assets/logo.svg");

impl AssetSource for KDataAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == "images/logo.svg" {
            return Ok(Some(Cow::Borrowed(LOGO_SVG)));
        }
        Ok(None)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        if "images/logo.svg".starts_with(path) {
            return Ok(vec![SharedString::from("images/logo.svg")]);
        }
        Ok(Vec::new())
    }
}
