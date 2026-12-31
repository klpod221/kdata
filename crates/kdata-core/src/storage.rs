// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod connections;
pub mod history;
pub mod saved;
pub mod schema;

use std::fs;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::Result;
use crate::models::AppSettings;

/// Local SQLite metadata store for saved connections, query history, and settings.
pub struct MetadataStore {
    conn: Connection,
}

impl MetadataStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
        schema::init_schema(&conn)?;
        Ok(Self { conn })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        schema::init_schema(&conn)?;
        Ok(Self { conn })
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let val = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(val)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn load_settings(&self) -> AppSettings {
        let mut s = AppSettings::default();
        if let Ok(Some(v)) = self.get_setting("theme_mode") {
            s.theme_mode = v;
        }
        if let Ok(Some(v)) = self.get_setting("accent_hex")
            && let Ok(parsed) = v.parse::<u32>()
        {
            s.accent_hex = parsed;
        }
        if let Ok(Some(v)) = self.get_setting("page_size")
            && let Ok(parsed) = v.parse::<usize>()
        {
            s.page_size = parsed.clamp(10, 1000);
        }
        if let Ok(Some(v)) = self.get_setting("query_timeout_secs")
            && let Ok(parsed) = v.parse::<u64>()
        {
            s.query_timeout_secs = parsed.clamp(5, 600);
        }
        if let Ok(Some(v)) = self.get_setting("editor_font_size")
            && let Ok(parsed) = v.parse::<u16>()
        {
            s.editor_font_size = parsed.clamp(10, 24);
        }
        s
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        self.set_setting("theme_mode", &settings.theme_mode)?;
        self.set_setting("accent_hex", &settings.accent_hex.to_string())?;
        self.set_setting("page_size", &settings.page_size.to_string())?;
        self.set_setting("query_timeout_secs", &settings.query_timeout_secs.to_string())?;
        self.set_setting("editor_font_size", &settings.editor_font_size.to_string())?;
        Ok(())
    }

    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }
}
