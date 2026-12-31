// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use rusqlite::params;

use crate::error::Result;
use crate::models::{
    ConnectionConfig, EngineKind, EnvironmentTag, SshAuthKind, SshConfig, SslMode,
};
use crate::storage::MetadataStore;

impl MetadataStore {
    pub fn upsert_connection(&self, cfg: &ConnectionConfig) -> Result<()> {
        self.conn().execute(
            "INSERT INTO connections (
                id, name, folder, engine, host, port, database, username,
                ssl_mode, ssl_ca_path,
                ssh_enabled, ssh_host, ssh_port, ssh_username, ssh_auth_kind, ssh_key_path,
                env_tag, read_only, created_at_unix, updated_at_unix
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                folder = excluded.folder,
                engine = excluded.engine,
                host = excluded.host,
                port = excluded.port,
                database = excluded.database,
                username = excluded.username,
                ssl_mode = excluded.ssl_mode,
                ssl_ca_path = excluded.ssl_ca_path,
                ssh_enabled = excluded.ssh_enabled,
                ssh_host = excluded.ssh_host,
                ssh_port = excluded.ssh_port,
                ssh_username = excluded.ssh_username,
                ssh_auth_kind = excluded.ssh_auth_kind,
                ssh_key_path = excluded.ssh_key_path,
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
                cfg.ssl_ca_path,
                cfg.ssh.enabled as i32,
                cfg.ssh.host,
                cfg.ssh.port,
                cfg.ssh.username,
                cfg.ssh.auth_kind.as_str(),
                cfg.ssh.private_key_path,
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
                    ssl_mode, ssl_ca_path,
                    ssh_enabled, ssh_host, ssh_port, ssh_username, ssh_auth_kind, ssh_key_path,
                    env_tag, read_only, created_at_unix, updated_at_unix
             FROM connections
             ORDER BY folder ASC, name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let engine: String = row.get(3)?;
            let ssl_mode: String = row.get(8)?;
            let ssh_auth: String = row.get(14)?;
            let env_tag: String = row.get(16)?;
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
                ssl_ca_path: row.get(9)?,
                ssh: SshConfig {
                    enabled: row.get::<_, i32>(10)? != 0,
                    host: row.get(11)?,
                    port: row.get(12)?,
                    username: row.get(13)?,
                    auth_kind: SshAuthKind::from_db(&ssh_auth),
                    private_key_path: row.get(15)?,
                },
                env_tag: EnvironmentTag::from_db(&env_tag),
                read_only: row.get::<_, i32>(17)? != 0,
                created_at_unix: row.get(18)?,
                updated_at_unix: row.get(19)?,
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
            ssl_ca_path: String::new(),
            ssh: SshConfig::default(),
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
