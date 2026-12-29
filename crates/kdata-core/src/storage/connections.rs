// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use rusqlite::params;

use crate::error::Result;
use crate::models::{ConnectionConfig, EngineKind, EnvironmentTag, SslMode};
use crate::storage::MetadataStore;

impl MetadataStore {
    pub fn upsert_connection(&self, cfg: &ConnectionConfig) -> Result<()> {
        self.conn().execute(
            "INSERT INTO connections (
                id, name, folder, engine, host, port, database, username,
                ssl_mode, env_tag, read_only, created_at_unix, updated_at_unix
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                folder = excluded.folder,
                engine = excluded.engine,
                host = excluded.host,
                port = excluded.port,
                database = excluded.database,
                username = excluded.username,
                ssl_mode = excluded.ssl_mode,
                env_tag = excluded.env_tag,
                read_only = excluded.read_only,
                updated_at_unix = excluded.updated_at_unix",
            params![
                cfg.id,
                cfg.name,
                cfg.folder,
                cfg.engine.as_str(),
                cfg.host,
                cfg.port,
                cfg.database,
                cfg.username,
                cfg.ssl_mode.as_str(),
                cfg.env_tag.as_str(),
                cfg.read_only as i32,
                cfg.created_at_unix,
                cfg.updated_at_unix,
            ],
        )?;
        Ok(())
    }

    pub fn list_connections(&self) -> Result<Vec<ConnectionConfig>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, name, folder, engine, host, port, database, username,
                    ssl_mode, env_tag, read_only, created_at_unix, updated_at_unix
             FROM connections
             ORDER BY folder ASC, name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let engine: String = row.get(3)?;
            let ssl_mode: String = row.get(8)?;
            let env_tag: String = row.get(9)?;
            Ok(ConnectionConfig {
                id: row.get(0)?,
                name: row.get(1)?,
                folder: row.get(2)?,
                engine: EngineKind::from_db(&engine),
                host: row.get(4)?,
                port: row.get(5)?,
                database: row.get(6)?,
                username: row.get(7)?,
                ssl_mode: SslMode::from_db(&ssl_mode),
                env_tag: EnvironmentTag::from_db(&env_tag),
                read_only: row.get::<_, i32>(10)? != 0,
                created_at_unix: row.get(11)?,
                updated_at_unix: row.get(12)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn delete_connection(&self, id: &str) -> Result<()> {
        self.conn()
            .execute("DELETE FROM connections WHERE id = ?1", params![id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_crud_round_trip() {
        let store = MetadataStore::open_in_memory().unwrap();
        let cfg = ConnectionConfig {
            id: "c1".into(),
            name: "Local SQLite".into(),
            folder: "Dev".into(),
            engine: EngineKind::Sqlite,
            host: String::new(),
            port: 0,
            database: ":memory:".into(),
            username: String::new(),
            ssl_mode: SslMode::Disable,
            env_tag: EnvironmentTag::Local,
            read_only: false,
            created_at_unix: 100,
            updated_at_unix: 100,
        };
        store.upsert_connection(&cfg).unwrap();
        let list = store.list_connections().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Local SQLite");

        store.delete_connection("c1").unwrap();
        assert!(store.list_connections().unwrap().is_empty());
    }
}
