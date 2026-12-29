// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod postgres;
pub mod sqlite;

use std::sync::Arc;

use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

use crate::error::{KDataError, Result};
use crate::models::{
    ConnectionConfig, ConnectionSecret, EngineKind, QueryResult, SchemaNode, ServerInfo,
    TablePageQuery, TableTarget,
};

/// Unified async interface implemented by every database engine driver.
#[async_trait]
pub trait DatabaseDriver: Send + Sync {
    async fn test_connection(&self) -> Result<ServerInfo>;
    async fn list_schema_tree(&self) -> Result<Vec<SchemaNode>>;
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
    match config.engine {
        EngineKind::Sqlite => {
            let driver = sqlite::SqliteDriver::connect(config)?;
            Ok(Arc::new(driver))
        }
        EngineKind::Postgres => {
            let driver = postgres::PostgresDriver::connect(config, secret).await?;
            Ok(Arc::new(driver))
        }
        other => Err(KDataError::NotImplemented(format!(
            "{} driver is scheduled on the roadmap (see ROADMAP.md)",
            other.label()
        ))),
    }
}
