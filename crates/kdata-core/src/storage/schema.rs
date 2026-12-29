// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use rusqlite::Connection;

use crate::error::Result;

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS connections (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    folder          TEXT NOT NULL DEFAULT '',
    engine          TEXT NOT NULL,
    host            TEXT NOT NULL DEFAULT '',
    port            INTEGER NOT NULL DEFAULT 0,
    database        TEXT NOT NULL DEFAULT '',
    username        TEXT NOT NULL DEFAULT '',
    ssl_mode        TEXT NOT NULL DEFAULT 'prefer',
    env_tag         TEXT NOT NULL DEFAULT 'local',
    read_only       INTEGER NOT NULL DEFAULT 0,
    created_at_unix INTEGER NOT NULL,
    updated_at_unix INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS query_history (
    id               TEXT PRIMARY KEY,
    connection_id    TEXT NOT NULL,
    connection_name  TEXT NOT NULL,
    database         TEXT NOT NULL DEFAULT '',
    sql              TEXT NOT NULL,
    elapsed_ms       INTEGER NOT NULL DEFAULT 0,
    row_count        INTEGER,
    error            TEXT,
    executed_at_unix INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_query_history_time ON query_history(executed_at_unix DESC);

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

pub fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(SCHEMA_SQL)?;
    Ok(())
}
