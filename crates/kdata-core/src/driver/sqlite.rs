// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::{Arc, Mutex};
use std::time::Instant;

use async_trait::async_trait;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};
use tokio_util::sync::CancellationToken;

use crate::driver::{DatabaseDriver, quote_ident, split_sql_statements};
use crate::error::{KDataError, Result};
use crate::models::{
    CellValue, ColumnMeta, ConnectionConfig, EngineKind, ForeignKeyInfo, QueryResult, RowMutation,
    SchemaNode, SchemaNodeKind, ServerInfo, TableMetadata, TablePageQuery, TableTarget,
    generate_mutation_sql,
};
use crate::safety::is_write_statement;

pub struct SqliteDriver {
    conn: Arc<Mutex<Connection>>,
    read_only: bool,
    db_label: String,
}

impl SqliteDriver {
    pub fn connect(config: &ConnectionConfig) -> Result<Self> {
        let path = config.database.trim();
        let conn = if path.is_empty() || path == ":memory:" {
            Connection::open_in_memory()?
        } else if config.read_only {
            Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )?
        } else {
            Connection::open(path)?
        };
        let db_label = if path.is_empty() || path == ":memory:" {
            "main".to_string()
        } else {
            std::path::Path::new(path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("main")
                .to_string()
        };
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            read_only: config.read_only,
            db_label,
        })
    }
}

fn sqlite_value_to_cell(val: ValueRef<'_>) -> CellValue {
    match val {
        ValueRef::Null => CellValue::Null,
        ValueRef::Integer(i) => CellValue::Int(i),
        ValueRef::Real(f) => CellValue::Float(f),
        ValueRef::Text(bytes) => CellValue::Text(String::from_utf8_lossy(bytes).into_owned()),
        ValueRef::Blob(bytes) => CellValue::Bytes(bytes.to_vec()),
    }
}

fn run_select(conn: &Connection, sql: &str) -> Result<QueryResult> {
    let start = Instant::now();
    let mut stmt = conn.prepare(sql)?;
    let col_count = stmt.column_count();
    let mut columns = Vec::with_capacity(col_count);
    for i in 0..col_count {
        let name = stmt.column_name(i).unwrap_or("").to_string();
        columns.push(ColumnMeta::new(name, ""));
    }
    let mut rows = Vec::new();
    let mut qrows = stmt.query([])?;
    while let Some(row) = qrows.next()? {
        let mut cells = Vec::with_capacity(col_count);
        for i in 0..col_count {
            cells.push(sqlite_value_to_cell(row.get_ref(i)?));
        }
        rows.push(cells);
    }
    Ok(QueryResult {
        columns,
        rows,
        elapsed_ms: start.elapsed().as_millis() as u64,
        affected_rows: None,
        total_rows: None,
        messages: Vec::new(),
    })
}

fn inspect_table_children(conn: &Connection, table_name: &str) -> Result<Vec<SchemaNode>> {
    let mut children = Vec::new();
    let quoted = quote_ident(table_name);

    if let Ok(mut stmt) = conn.prepare(&format!("PRAGMA table_info({quoted})")) {
        let cols = stmt
            .query_map([], |row| {
                let col_name: String = row.get(1)?;
                let col_type: String = row.get::<_, Option<String>>(2)?.unwrap_or_default();
                let pk: i32 = row.get(5)?;
                let detail = if pk > 0 {
                    format!("{col_type} PK")
                } else {
                    col_type
                };
                Ok(SchemaNode {
                    id: format!("col:{table_name}:{col_name}"),
                    label: col_name,
                    kind: SchemaNodeKind::Column,
                    schema: "main".to_string(),
                    detail,
                    children: Vec::new(),
                })
            })?
            .filter_map(std::result::Result::ok);
        children.extend(cols);
    }

    if let Ok(mut stmt) = conn.prepare(&format!("PRAGMA index_list({quoted})")) {
        let idxs = stmt
            .query_map([], |row| {
                let idx_name: String = row.get(1)?;
                let unique: i32 = row.get(2)?;
                Ok(SchemaNode {
                    id: format!("idx:{table_name}:{idx_name}"),
                    label: idx_name,
                    kind: SchemaNodeKind::Index,
                    schema: "main".to_string(),
                    detail: if unique != 0 { "UNIQUE" } else { "INDEX" }.to_string(),
                    children: Vec::new(),
                })
            })?
            .filter_map(std::result::Result::ok);
        children.extend(idxs);
    }

    if let Ok(mut stmt) = conn.prepare(&format!("PRAGMA foreign_key_list({quoted})")) {
        let fks = stmt
            .query_map([], |row| {
                let ref_table: String = row.get(2)?;
                let from_col: String = row.get(3)?;
                let to_col: String = row.get(4)?;
                Ok(SchemaNode {
                    id: format!("fk:{table_name}:{from_col}:{ref_table}:{to_col}"),
                    label: format!("{from_col} → {ref_table}.{to_col}"),
                    kind: SchemaNodeKind::ForeignKey,
                    schema: "main".to_string(),
                    detail: "FK".to_string(),
                    children: Vec::new(),
                })
            })?
            .filter_map(std::result::Result::ok);
        children.extend(fks);
    }

    Ok(children)
}

#[async_trait]
impl DatabaseDriver for SqliteDriver {
    async fn test_connection(&self) -> Result<ServerInfo> {
        let conn = self.conn.clone();
        tokio::task::spawn_blocking(move || {
            let start = Instant::now();
            let guard = conn
                .lock()
                .map_err(|_| KDataError::Connection("SQLite mutex poisoned".into()))?;
            let version: String = guard.query_row("SELECT sqlite_version()", [], |r| r.get(0))?;
            Ok(ServerInfo {
                version: format!("SQLite {version}"),
                latency_ms: start.elapsed().as_millis() as u64,
            })
        })
        .await
        .map_err(|e| KDataError::Connection(e.to_string()))?
    }

    async fn list_schema_tree(&self) -> Result<Vec<SchemaNode>> {
        let conn = self.conn.clone();
        let db_label = self.db_label.clone();
        tokio::task::spawn_blocking(move || {
            let guard = conn
                .lock()
                .map_err(|_| KDataError::Connection("SQLite mutex poisoned".into()))?;
            let mut stmt = guard.prepare(
                "SELECT name, type FROM sqlite_master
                 WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%'
                 ORDER BY type ASC, name ASC",
            )?;
            let objects: Vec<(String, String)> = stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .filter_map(std::result::Result::ok)
                .collect();

            let mut tables_and_views = Vec::new();
            for (name, obj_type) in objects {
                let kind = if obj_type == "view" {
                    SchemaNodeKind::View
                } else {
                    SchemaNodeKind::Table
                };
                let children = inspect_table_children(&guard, &name).unwrap_or_default();
                tables_and_views.push(SchemaNode {
                    id: format!("{obj_type}:{name}"),
                    label: name,
                    kind,
                    schema: "main".to_string(),
                    detail: if obj_type == "view" { "VIEW" } else { "TABLE" }.to_string(),
                    children,
                });
            }

            Ok(vec![SchemaNode {
                id: format!("db:{db_label}"),
                label: db_label,
                kind: SchemaNodeKind::Database,
                schema: "main".to_string(),
                detail: "SQLite".to_string(),
                children: tables_and_views,
            }])
        })
        .await
        .map_err(|e| KDataError::Connection(e.to_string()))?
    }

    async fn table_metadata(&self, target: &TableTarget) -> Result<TableMetadata> {
        let conn = self.conn.clone();
        let table = target.table.clone();
        tokio::task::spawn_blocking(move || {
            let guard = conn
                .lock()
                .map_err(|_| KDataError::Connection("SQLite mutex poisoned".into()))?;
            let quoted = quote_ident(&table);
            let mut pks = Vec::new();
            if let Ok(mut stmt) = guard.prepare(&format!("PRAGMA table_info({quoted})")) {
                let mut pk_pairs: Vec<(i32, String)> = stmt
                    .query_map([], |row| {
                        let name: String = row.get(1)?;
                        let pk_ord: i32 = row.get(5)?;
                        Ok((pk_ord, name))
                    })?
                    .filter_map(std::result::Result::ok)
                    .filter(|(ord, _)| *ord > 0)
                    .collect();
                pk_pairs.sort_by_key(|(ord, _)| *ord);
                pks = pk_pairs.into_iter().map(|(_, n)| n).collect();
            }

            let mut fks = Vec::new();
            if let Ok(mut stmt) = guard.prepare(&format!("PRAGMA foreign_key_list({quoted})")) {
                let rows = stmt
                    .query_map([], |row| {
                        Ok(ForeignKeyInfo {
                            from_col: row.get(3)?,
                            ref_schema: "main".to_string(),
                            ref_table: row.get(2)?,
                            ref_col: row.get(4)?,
                        })
                    })?
                    .filter_map(std::result::Result::ok);
                fks.extend(rows);
            }

            Ok(TableMetadata {
                primary_keys: pks,
                foreign_keys: fks,
            })
        })
        .await
        .map_err(|e| KDataError::Connection(e.to_string()))?
    }

    async fn table_ddl(&self, target: &TableTarget) -> Result<String> {
        let conn = self.conn.clone();
        let table = target.table.clone();
        tokio::task::spawn_blocking(move || {
            let guard = conn
                .lock()
                .map_err(|_| KDataError::Connection("SQLite mutex poisoned".into()))?;
            let sql: String = guard
                .query_row(
                    "SELECT COALESCE(sql, '') FROM sqlite_master WHERE name = ?1 LIMIT 1",
                    [&table],
                    |r| r.get(0),
                )
                .unwrap_or_default();
            Ok(sql)
        })
        .await
        .map_err(|e| KDataError::Connection(e.to_string()))?
    }

    async fn fetch_table_page(
        &self,
        target: &TableTarget,
        query: &TablePageQuery,
    ) -> Result<QueryResult> {
        let conn = self.conn.clone();
        let table = target.table.clone();
        let q = query.clone();
        tokio::task::spawn_blocking(move || {
            let guard = conn
                .lock()
                .map_err(|_| KDataError::Connection("SQLite mutex poisoned".into()))?;
            let quoted = quote_ident(&table);
            let where_clause = if q.filter.trim().is_empty() {
                String::new()
            } else {
                format!(" WHERE {}", q.filter.trim())
            };
            let order_clause = match q.sort_col.as_deref() {
                Some(col) if !col.trim().is_empty() => format!(
                    " ORDER BY {} {}",
                    quote_ident(col),
                    if q.sort_asc { "ASC" } else { "DESC" }
                ),
                _ => String::new(),
            };
            let page_size = q.page_size.max(1);
            let offset = q.page.saturating_sub(1) * page_size;
            let count_sql = format!("SELECT COUNT(*) FROM {quoted}{where_clause}");
            let total_rows: usize = guard
                .query_row(&count_sql, [], |r| r.get::<_, i64>(0))
                .unwrap_or(0)
                .max(0) as usize;
            let sql = format!(
                "SELECT * FROM {quoted}{where_clause}{order_clause} LIMIT {page_size} OFFSET {offset}"
            );
            let mut result = run_select(&guard, &sql)?;
            result.total_rows = Some(total_rows);
            Ok(result)
        })
        .await
        .map_err(|e| KDataError::Connection(e.to_string()))?
    }

    async fn execute_sql(
        &self,
        sql: &str,
        cancel: CancellationToken,
    ) -> Result<Vec<QueryResult>> {
        let statements = split_sql_statements(sql);
        if statements.is_empty() {
            return Ok(Vec::new());
        }
        let read_only = self.read_only;
        let conn = self.conn.clone();
        let handle = conn.lock().ok().map(|g| g.get_interrupt_handle());

        let cancel_task = cancel.clone();
        let watcher = tokio::spawn(async move {
            cancel_task.cancelled().await;
            if let Some(h) = handle {
                h.interrupt();
            }
        });

        let res = tokio::task::spawn_blocking(move || {
            let guard = conn
                .lock()
                .map_err(|_| KDataError::Connection("SQLite mutex poisoned".into()))?;
            let mut results = Vec::new();
            for stmt_sql in statements {
                if cancel.is_cancelled() {
                    return Err(KDataError::Cancelled);
                }
                let is_write = is_write_statement(&stmt_sql);
                if read_only && is_write {
                    return Err(KDataError::InvalidInput(
                        "Connection is Read-Only; write statements are blocked.".into(),
                    ));
                }
                if !is_write {
                    results.push(run_select(&guard, &stmt_sql)?);
                } else {
                    let start = Instant::now();
                    let affected = guard.execute(&stmt_sql, [])?;
                    results.push(QueryResult {
                        columns: Vec::new(),
                        rows: Vec::new(),
                        elapsed_ms: start.elapsed().as_millis() as u64,
                        affected_rows: Some(affected as u64),
                        total_rows: None,
                        messages: vec![format!("{affected} row(s) affected")],
                    });
                }
            }
            Ok(results)
        })
        .await
        .map_err(|e| KDataError::Connection(e.to_string()))?;

        watcher.abort();
        res
    }

    async fn apply_mutations(
        &self,
        target: &TableTarget,
        mutations: &[RowMutation],
    ) -> Result<u64> {
        if self.read_only {
            return Err(KDataError::InvalidInput(
                "Connection is Read-Only; edits cannot be committed.".into(),
            ));
        }
        let stmts = generate_mutation_sql(EngineKind::Sqlite, target, mutations);
        if stmts.is_empty() {
            return Ok(0);
        }
        let conn = self.conn.clone();
        tokio::task::spawn_blocking(move || {
            let mut guard = conn
                .lock()
                .map_err(|_| KDataError::Connection("SQLite mutex poisoned".into()))?;
            let tx = guard.transaction()?;
            let mut total = 0u64;
            for sql in stmts {
                total += tx.execute(&sql, [])? as u64;
            }
            tx.commit()?;
            Ok(total)
        })
        .await
        .map_err(|e| KDataError::Connection(e.to_string()))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{EnvironmentTag, SshConfig, SslMode};

    fn mem_config() -> ConnectionConfig {
        ConnectionConfig {
            id: "test".into(),
            name: "Memory".into(),
            folder: String::new(),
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
            created_at_unix: 0,
            updated_at_unix: 0,
        }
    }

    #[tokio::test]
    async fn sqlite_driver_end_to_end_with_metadata_and_mutations() {
        let driver = SqliteDriver::connect(&mem_config()).unwrap();
        let info = driver.test_connection().await.unwrap();
        assert!(info.version.starts_with("SQLite "));

        let results = driver
            .execute_sql(
                "CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
                 CREATE TABLE posts (id INTEGER PRIMARY KEY, user_id INTEGER REFERENCES users(id), title TEXT);
                 INSERT INTO users (name) VALUES ('Alice'), ('Bob'), ('Charlie');
                 SELECT id, name FROM users ORDER BY id;",
                CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(results.len(), 4);
        assert_eq!(results[3].rows.len(), 3);

        let target = TableTarget {
            database: "main".into(),
            schema: "main".into(),
            table: "posts".into(),
        };
        let meta = driver.table_metadata(&target).await.unwrap();
        assert_eq!(meta.primary_keys, vec!["id".to_string()]);
        assert_eq!(meta.foreign_keys.len(), 1);
        assert_eq!(meta.foreign_keys[0].ref_table, "users");

        let users_target = TableTarget {
            database: "main".into(),
            schema: "main".into(),
            table: "users".into(),
        };
        let affected = driver
            .apply_mutations(
                &users_target,
                &[
                    RowMutation::Update {
                        pk_values: vec![("id".into(), CellValue::Int(2))],
                        changes: vec![("name".into(), CellValue::Text("Bobby".into()))],
                    },
                    RowMutation::Delete {
                        pk_values: vec![("id".into(), CellValue::Int(3))],
                    },
                ],
            )
            .await
            .unwrap();
        assert_eq!(affected, 2);

        let page = driver
            .fetch_table_page(&users_target, &TablePageQuery::default())
            .await
            .unwrap();
        assert_eq!(page.total_rows, Some(2));
        assert_eq!(page.rows[1][1], CellValue::Text("Bobby".into()));
    }
}
