// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

/// KData-specific assets (logo). Standard Lucide SVG icons are served by
/// `klpod221_ui::UiKitAssets` via `CompositeAssetSource`.
pub struct KDataAssets;

pub const LOGO_SVG: &[u8] = include_bytes!("../../../assets/logo.svg");
pub const LOGO_PNG: &[u8] = include_bytes!("../../../packaging/icons/kdata-256.png");

impl AssetSource for KDataAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match path {
            "images/logo.svg" => Ok(Some(Cow::Borrowed(LOGO_SVG))),
            "images/logo_256.png" => Ok(Some(Cow::Borrowed(LOGO_PNG))),
            _ => Ok(None),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut out = Vec::new();
        for p in ["images/logo.svg", "images/logo_256.png"] {
            if p.starts_with(path) {
                out.push(SharedString::from(p));
            }
        }
        Ok(out)
    }
}
