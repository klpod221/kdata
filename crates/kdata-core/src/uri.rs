// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use chrono::Utc;
use url::Url;
use uuid::Uuid;

use crate::error::{KDataError, Result};
use crate::models::{ConnectionConfig, ConnectionSecret, EngineKind, EnvironmentTag, SslMode};

/// Parses a database URI (`postgres://`, `postgresql://`, `sqlite://`) or local SQLite file path
/// into a `ConnectionConfig` and `ConnectionSecret`.
pub fn parse_connection_uri(raw: &str) -> Result<(ConnectionConfig, ConnectionSecret)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(KDataError::InvalidInput("Connection URI is empty".into()));
    }

    let now = Utc::now().timestamp();
    if trimmed == ":memory:"
        || (!trimmed.contains("://")
            && (trimmed.ends_with(".db")
                || trimmed.ends_with(".sqlite")
                || trimmed.ends_with(".sqlite3")
                || trimmed.starts_with('/')
                || trimmed.starts_with("./")))
    {
        let name = if trimmed == ":memory:" {
            "SQLite Memory".to_string()
        } else {
            std::path::Path::new(trimmed)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("SQLite")
                .to_string()
        };
        return Ok((
            ConnectionConfig {
                id: Uuid::new_v4().to_string(),
                name,
                folder: String::new(),
                engine: EngineKind::Sqlite,
                host: String::new(),
                port: 0,
                database: trimmed.to_string(),
                username: String::new(),
                ssl_mode: SslMode::Disable,
                env_tag: EnvironmentTag::Local,
                read_only: false,
                created_at_unix: now,
                updated_at_unix: now,
            },
            ConnectionSecret::default(),
        ));
    }

    let url = Url::parse(trimmed)
        .map_err(|e| KDataError::InvalidInput(format!("Invalid connection URI: {e}")))?;

    match url.scheme() {
        "sqlite" => {
            let path = if url.path().is_empty() || url.path() == "/:memory:" {
                ":memory:".to_string()
            } else {
                url.path().to_string()
            };
            let name = if path == ":memory:" {
                "SQLite Memory".to_string()
            } else {
                std::path::Path::new(&path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("SQLite")
                    .to_string()
            };
            Ok((
                ConnectionConfig {
                    id: Uuid::new_v4().to_string(),
                    name,
                    folder: String::new(),
                    engine: EngineKind::Sqlite,
                    host: String::new(),
                    port: 0,
                    database: path,
                    username: String::new(),
                    ssl_mode: SslMode::Disable,
                    env_tag: EnvironmentTag::Local,
                    read_only: false,
                    created_at_unix: now,
                    updated_at_unix: now,
                },
                ConnectionSecret::default(),
            ))
        }
        "postgres" | "postgresql" => {
            let host = url.host_str().unwrap_or("localhost").to_string();
            let port = url.port().unwrap_or(5432);
            let database = url.path().trim_start_matches('/').to_string();
            let username = percent_decode(url.username());
            let password = url.password().map(percent_decode).unwrap_or_default();
            let mut ssl_mode = SslMode::Prefer;
            for (k, v) in url.query_pairs() {
                if k == "sslmode" {
                    ssl_mode = match v.to_ascii_lowercase().as_str() {
                        "disable" => SslMode::Disable,
                        "require" | "verify-ca" | "verify-full" => SslMode::Require,
                        _ => SslMode::Prefer,
                    };
                }
            }
            let db_label = if database.is_empty() {
                "postgres"
            } else {
                &database
            };
            let name = format!("{db_label}@{host}");
            Ok((
                ConnectionConfig {
                    id: Uuid::new_v4().to_string(),
                    name,
                    folder: String::new(),
                    engine: EngineKind::Postgres,
                    host,
                    port,
                    database,
                    username,
                    ssl_mode,
                    env_tag: EnvironmentTag::Local,
                    read_only: false,
                    created_at_unix: now,
                    updated_at_unix: now,
                },
                ConnectionSecret { password },
            ))
        }
        other => Err(KDataError::NotImplemented(format!(
            "URI scheme '{other}://' is planned for an upcoming release"
        ))),
    }
}

fn percent_decode(input: &str) -> String {
    let mut bytes = Vec::with_capacity(input.len());
    let raw = input.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%'
            && i + 2 < raw.len()
            && let (Some(hi), Some(lo)) = (hex_val(raw[i + 1]), hex_val(raw[i + 2]))
        {
            bytes.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        bytes.push(raw[i]);
        i += 1;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_postgres_uri_with_ssl_and_encoded_password() {
        let (cfg, sec) =
            parse_connection_uri("postgresql://admin:p%40ss%3Aword@db.example.com:6432/appdb?sslmode=require")
                .unwrap();
        assert_eq!(cfg.engine, EngineKind::Postgres);
        assert_eq!(cfg.host, "db.example.com");
        assert_eq!(cfg.port, 6432);
        assert_eq!(cfg.database, "appdb");
        assert_eq!(cfg.username, "admin");
        assert_eq!(cfg.ssl_mode, SslMode::Require);
        assert_eq!(sec.password, "p@ss:word");
    }

    #[test]
    fn parses_sqlite_uri_and_path() {
        let (mem, _) = parse_connection_uri(":memory:").unwrap();
        assert_eq!(mem.engine, EngineKind::Sqlite);
        assert_eq!(mem.database, ":memory:");

        let (file, _) = parse_connection_uri("sqlite:///tmp/demo.sqlite").unwrap();
        assert_eq!(file.engine, EngineKind::Sqlite);
        assert_eq!(file.database, "/tmp/demo.sqlite");
        assert_eq!(file.name, "demo.sqlite");
    }
}
