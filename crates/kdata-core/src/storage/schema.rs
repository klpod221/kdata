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
    ssl_ca_path     TEXT NOT NULL DEFAULT '',
    ssh_enabled     INTEGER NOT NULL DEFAULT 0,
    ssh_host        TEXT NOT NULL DEFAULT '',
    ssh_port        INTEGER NOT NULL DEFAULT 22,
    ssh_username    TEXT NOT NULL DEFAULT '',
    ssh_auth_kind   TEXT NOT NULL DEFAULT 'password',
    ssh_key_path    TEXT NOT NULL DEFAULT '',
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

CREATE TABLE IF NOT EXISTS saved_queries (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    connection_id   TEXT NOT NULL DEFAULT '',
    database        TEXT NOT NULL DEFAULT '',
    sql             TEXT NOT NULL,
    updated_at_unix INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS workspace_tabs (
    id            TEXT PRIMARY KEY,
    kind          TEXT NOT NULL,
    title         TEXT NOT NULL,
    connection_id TEXT NOT NULL DEFAULT '',
    database      TEXT NOT NULL DEFAULT '',
    schema        TEXT NOT NULL DEFAULT '',
    table_name    TEXT NOT NULL DEFAULT '',
    sql           TEXT NOT NULL DEFAULT '',
    position      INTEGER NOT NULL DEFAULT 0
);
"#;

pub fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(SCHEMA_SQL)?;
    ensure_column(conn, "connections", "ssl_ca_path", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "connections", "ssh_enabled", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(conn, "connections", "ssh_host", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "connections", "ssh_port", "INTEGER NOT NULL DEFAULT 22")?;
    ensure_column(conn, "connections", "ssh_username", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(
        conn,
        "connections",
        "ssh_auth_kind",
        "TEXT NOT NULL DEFAULT 'password'",
    )?;
    ensure_column(conn, "connections", "ssh_key_path", "TEXT NOT NULL DEFAULT ''")?;
    Ok(())
}

fn ensure_column(conn: &Connection, table: &str, column: &str, sql_type: &str) -> Result<()> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let exists = stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .filter_map(std::result::Result::ok)
        .any(|name| name == column);
    if !exists {
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {sql_type};"))?;
    }
    Ok(())
}
