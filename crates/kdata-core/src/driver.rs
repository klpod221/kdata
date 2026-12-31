// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod mongo;
pub mod mssql;
pub mod mysql;
pub mod postgres;
pub mod redis;
pub mod sqlite;

use std::sync::Arc;

use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

use crate::error::{KDataError, Result};
use crate::models::{
    ConnectionConfig, ConnectionSecret, EngineKind, QueryResult, RowMutation, SchemaNode,
    ServerInfo, TableMetadata, TablePageQuery, TableTarget,
};
use crate::tunnel::SshTunnel;

/// Unified async interface implemented by every database engine driver.
#[async_trait]
pub trait DatabaseDriver: Send + Sync {
    async fn test_connection(&self) -> Result<ServerInfo>;
    async fn list_schema_tree(&self) -> Result<Vec<SchemaNode>>;
    async fn table_metadata(&self, target: &TableTarget) -> Result<TableMetadata>;
    async fn table_ddl(&self, target: &TableTarget) -> Result<String>;
    async fn fetch_table_page(
        &self,
        target: &TableTarget,
        query: &TablePageQuery,
    ) -> Result<QueryResult>;
    async fn execute_sql(
        &self,
        sql: &str,
        cancel: CancellationToken,
    ) -> Result<Vec<QueryResult>>;
    async fn apply_mutations(
        &self,
        target: &TableTarget,
        mutations: &[RowMutation],
    ) -> Result<u64>;
}

struct TunneledDriver {
    inner: Arc<dyn DatabaseDriver>,
    _tunnel: Arc<SshTunnel>,
}

#[async_trait]
impl DatabaseDriver for TunneledDriver {
    async fn test_connection(&self) -> Result<ServerInfo> {
        self.inner.test_connection().await
    }

    async fn list_schema_tree(&self) -> Result<Vec<SchemaNode>> {
        self.inner.list_schema_tree().await
    }

    async fn table_metadata(&self, target: &TableTarget) -> Result<TableMetadata> {
        self.inner.table_metadata(target).await
    }

    async fn table_ddl(&self, target: &TableTarget) -> Result<String> {
        self.inner.table_ddl(target).await
    }

    async fn fetch_table_page(
        &self,
        target: &TableTarget,
        query: &TablePageQuery,
    ) -> Result<QueryResult> {
        self.inner.fetch_table_page(target, query).await
    }

    async fn execute_sql(
        &self,
        sql: &str,
        cancel: CancellationToken,
    ) -> Result<Vec<QueryResult>> {
        self.inner.execute_sql(sql, cancel).await
    }

    async fn apply_mutations(
        &self,
        target: &TableTarget,
        mutations: &[RowMutation],
    ) -> Result<u64> {
        self.inner.apply_mutations(target, mutations).await
    }
}

pub fn quote_ident(ident: &str) -> String {
    format!("\"{}\"", ident.replace('"', "\"\""))
}

/// Splits a SQL script into individual statements on `;` outside quotes and comments.
pub fn split_sql_statements(sql: &str) -> Vec<String> {
    let mut statements = Vec::new();
    let mut current = String::new();
    let mut chars = sql.chars().peekable();
    let mut in_single = false;
    let mut in_double = false;
    let mut in_line_comment = false;
    let mut in_block_comment = false;

    while let Some(c) = chars.next() {
        if in_line_comment {
            current.push(c);
            if c == '\n' {
                in_line_comment = false;
            }
            continue;
        }
        if in_block_comment {
            current.push(c);
            if c == '*' && chars.peek() == Some(&'/') {
                current.push(chars.next().unwrap());
                in_block_comment = false;
            }
            continue;
        }
        if in_single {
            current.push(c);
            if c == '\'' {
                if chars.peek() == Some(&'\'') {
                    current.push(chars.next().unwrap());
                } else {
                    in_single = false;
                }
            }
            continue;
        }
        if in_double {
            current.push(c);
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    current.push(chars.next().unwrap());
                } else {
                    in_double = false;
                }
            }
            continue;
        }

        match c {
            '-' if chars.peek() == Some(&'-') => {
                current.push(c);
                current.push(chars.next().unwrap());
                in_line_comment = true;
            }
            '/' if chars.peek() == Some(&'*') => {
                current.push(c);
                current.push(chars.next().unwrap());
                in_block_comment = true;
            }
            '\'' => {
                in_single = true;
                current.push(c);
            }
            '"' => {
                in_double = true;
                current.push(c);
            }
            ';' => {
                let stmt = current.trim().to_string();
                if !stmt.is_empty() {
                    statements.push(stmt);
                }
                current.clear();
            }
            _ => current.push(c),
        }
    }

    let tail = current.trim().to_string();
    if !tail.is_empty() {
        statements.push(tail);
    }
    statements
}

pub async fn connect_driver(
    config: &ConnectionConfig,
    secret: &ConnectionSecret,
) -> Result<Arc<dyn DatabaseDriver>> {
    if config.engine == EngineKind::Sqlite {
        let driver = sqlite::SqliteDriver::connect(config)?;
        return Ok(Arc::new(driver));
    }

    if !config.engine.is_implemented() {
        return Err(KDataError::NotImplemented(format!(
            "{} driver is scheduled on the roadmap (see ROADMAP.md)",
            config.engine.label()
        )));
    }

    let mut effective_cfg = config.clone();
    let tunnel = if config.ssh.enabled {
        let remote_host = if config.host.trim().is_empty() {
            "127.0.0.1"
        } else {
            config.host.trim()
        };
        let remote_port = if config.port == 0 {
            config.engine.default_port()
        } else {
            config.port
        };
        let tun = Arc::new(SshTunnel::start(&config.ssh, secret, remote_host, remote_port).await?);
        effective_cfg.host = "127.0.0.1".to_string();
        effective_cfg.port = tun.local_port();
        Some(tun)
    } else {
        None
    };

    let inner: Arc<dyn DatabaseDriver> = match effective_cfg.engine {
        EngineKind::Postgres => {
            Arc::new(postgres::PostgresDriver::connect(&effective_cfg, secret).await?)
        }
        EngineKind::Mysql => {
            Arc::new(mysql::MysqlDriver::connect(&effective_cfg, secret).await?)
        }
        EngineKind::Mssql => {
            Arc::new(mssql::MssqlDriver::connect(&effective_cfg, secret).await?)
        }
        EngineKind::Redis => {
            Arc::new(redis::RedisDriver::connect(&effective_cfg, secret).await?)
        }
        EngineKind::Mongo => {
            Arc::new(mongo::MongoDriver::connect(&effective_cfg, secret).await?)
        }
        EngineKind::Sqlite => unreachable!(),
    };

    match tunnel {
        Some(t) => Ok(Arc::new(TunneledDriver { inner, _tunnel: t })),
        None => Ok(inner),
    }
}
