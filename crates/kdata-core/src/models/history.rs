// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::connection::DEFAULT_ACCENT_HEX_DARK;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryHistoryEntry {
    pub id: String,
    pub connection_id: String,
    pub connection_name: String,
    pub database: String,
    pub sql: String,
    pub elapsed_ms: u64,
    pub row_count: Option<usize>,
    pub error: Option<String>,
    pub executed_at_unix: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme_mode: String,
    pub accent_hex: u32,
    pub page_size: usize,
    pub query_timeout_secs: u64,
    pub editor_font_size: u16,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme_mode: "dark".to_string(),
            accent_hex: DEFAULT_ACCENT_HEX_DARK,
            page_size: 100,
            query_timeout_secs: 30,
            editor_font_size: 13,
        }
    }
}
