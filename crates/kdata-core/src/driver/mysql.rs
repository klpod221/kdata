// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use async_trait::async_trait;
use mysql_async::prelude::Queryable;
use mysql_async::{OptsBuilder, Pool, Row, SslOpts, Value};
use tokio_util::sync::CancellationToken;

use crate::driver::split_sql_statements;
use crate::driver::DatabaseDriver;
use crate::error::{KDataError, Result};
use crate::models::{
    CellValue, ColumnMeta, ConnectionConfig, ConnectionSecret, EngineKind, ForeignKeyInfo,
    QueryResult, RowMutation, SchemaNode, SchemaNodeKind, ServerInfo, SslMode, TableMetadata,
    TablePageQuery, TableTarget, generate_mutation_sql, quote_ident_for,
};
use crate::safety::is_write_statement;

pub struct MysqlDriver {
    pool: Pool,
    read_only: bool,
    db_name: String,
}

impl MysqlDriver {
    pub async fn connect(config: &ConnectionConfig, secret: &ConnectionSecret) -> Result<Self> {
        let mut opts = OptsBuilder::default()
            .ip_or_hostname(config.host.trim())
            .tcp_port(if config.port == 0 { 3306 } else { config.port })
            .user(if config.username.is_empty() {
                None
            } else {
                Some(config.username.as_str())
            })
            .pass(if secret.password.is_empty() {
                None
            } else {
                Some(secret.password.as_str())
            })
            .db_name(if config.database.is_empty() {
                None
            } else {
                Some(config.database.as_str())
            });

        match config.ssl_mode {
            SslMode::Disable => {}
            SslMode::Prefer | SslMode::Require => {
                let mut ssl = SslOpts::default().with_danger_accept_invalid_certs(true);
                if !config.ssl_ca_path.trim().is_empty() {
                    let ca = Path::new(config.ssl_ca_path.trim()).to_path_buf();
                    ssl = ssl.with_root_certs(vec![ca.into()]);
                }
                opts = opts.ssl_opts(ssl);
            }
            SslMode::VerifyCa | SslMode::VerifyFull => {
                let mut ssl = SslOpts::default();
                if config.ssl_mode == SslMode::VerifyCa {
                    ssl = ssl.with_danger_skip_domain_validation(true);
                }
                if !config.ssl_ca_path.trim().is_empty() {
                    let ca = Path::new(config.ssl_ca_path.trim()).to_path_buf();
                    ssl = ssl.with_root_certs(vec![ca.into()]);
                }
                opts = opts.ssl_opts(ssl);
            }
        }

        let pool = Pool::new(opts);
        // Probe connection eagerly so Test Connection reports errors immediately.
        let mut conn = pool
            .get_conn()
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;
        conn.query_drop("SELECT 1")
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;
        drop(conn);

        Ok(Self {
            pool,
            read_only: config.read_only,
            db_name: config.database.clone(),
        })
    }
}

fn mysql_value_to_cell(val: Value) -> CellValue {
    match val {
        Value::NULL => CellValue::Null,
        Value::Int(i) => CellValue::Int(i),
        Value::UInt(u) => CellValue::Int(i64::try_from(u).unwrap_or(i64::MAX)),
        Value::Float(f) => CellValue::Float(f64::from(f)),
        Value::Double(d) => CellValue::Float(d),
        Value::Bytes(bytes) => match String::from_utf8(bytes) {
            Ok(s) => CellValue::Text(s),
            Err(e) => CellValue::Bytes(e.into_bytes()),
        },
        Value::Date(y, m, d, h, min, s, us) => {
            if h == 0 && min == 0 && s == 0 && us == 0 {
                CellValue::Text(format!("{y:04}-{m:02}-{d:02}"))
            } else {
                CellValue::Text(format!("{y:04}-{m:02}-{d:02} {h:02}:{min:02}:{s:02}"))
            }
        }
        Value::Time(neg, days, h, min, s, _us) => {
            let sign = if neg { "-" } else { "" };
            let total_h = days * 24 + u32::from(h);
            CellValue::Text(format!("{sign}{total_h:02}:{min:02}:{s:02}"))
        }
    }
}

fn convert_mysql_rows(rows: Vec<Row>, elapsed_ms: u64) -> QueryResult {
    if rows.is_empty() {
        return QueryResult {
            columns: Vec::new(),
            rows: Vec::new(),
            elapsed_ms,
            affected_rows: None,
            total_rows: None,
            messages: Vec::new(),
        };
    }
    let columns: Vec<ColumnMeta> = rows[0]
        .columns_ref()
        .iter()
        .map(|c| ColumnMeta::new(c.name_str().into_owned(), format!("{:?}", c.column_type())))
        .collect();
    let converted: Vec<Vec<CellValue>> = rows
        .into_iter()
        .map(|mut row| {
            let len = row.len();
            (0..len)
                .map(|i| row.take(i).map(mysql_value_to_cell).unwrap_or(CellValue::Null))
                .collect()
        })
        .collect();
    QueryResult {
        columns,
        rows: converted,
        elapsed_ms,
        affected_rows: None,
        total_rows: None,
        messages: Vec::new(),
    }
}

#[async_trait]
impl DatabaseDriver for MysqlDriver {
    async fn test_connection(&self) -> Result<ServerInfo> {
        let start = Instant::now();
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;
        let version: Option<String> = conn
            .query_first("SELECT VERSION()")
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;
        Ok(ServerInfo {
            version: format!("MySQL {}", version.unwrap_or_default()),
            latency_ms: start.elapsed().as_millis() as u64,
        })
    }

    async fn list_schema_tree(&self) -> Result<Vec<SchemaNode>> {
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;

        let filter_sql = if self.db_name.is_empty() {
            "TABLE_SCHEMA NOT IN ('information_schema','mysql','performance_schema','sys')"
                .to_string()
        } else {
            format!("TABLE_SCHEMA = '{}'", self.db_name.replace('\'', "''"))
        };

        let table_rows: Vec<(String, String, String)> = conn
            .query(format!(
                "SELECT TABLE_SCHEMA, TABLE_NAME, TABLE_TYPE
                 FROM information_schema.TABLES
                 WHERE {filter_sql}
                 ORDER BY TABLE_SCHEMA, TABLE_TYPE, TABLE_NAME"
            ))
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;

        let col_rows: Vec<(String, String, String, String)> = conn
            .query(format!(
                "SELECT TABLE_SCHEMA, TABLE_NAME, COLUMN_NAME, COLUMN_TYPE
                 FROM information_schema.COLUMNS
                 WHERE {filter_sql}
                 ORDER BY TABLE_SCHEMA, TABLE_NAME, ORDINAL_POSITION"
            ))
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;

        let mut cols_by_table: BTreeMap<(String, String), Vec<SchemaNode>> = BTreeMap::new();
        for (schema, table, col, dtype) in col_rows {
            cols_by_table
                .entry((schema.clone(), table.clone()))
                .or_default()
                .push(SchemaNode {
                    id: format!("col:{schema}.{table}.{col}"),
                    label: col,
                    kind: SchemaNodeKind::Column,
                    schema,
                    detail: dtype,
                    children: Vec::new(),
                });
        }

        let mut by_schema: BTreeMap<String, Vec<SchemaNode>> = BTreeMap::new();
        for (schema, table, ttype) in table_rows {
            let is_view = ttype.eq_ignore_ascii_case("VIEW");
            let children = cols_by_table
                .remove(&(schema.clone(), table.clone()))
                .unwrap_or_default();
            by_schema.entry(schema.clone()).or_default().push(SchemaNode {
                id: format!("{ttype}:{schema}.{table}"),
                label: table,
                kind: if is_view {
                    SchemaNodeKind::View
                } else {
                    SchemaNodeKind::Table
                },
                schema,
                detail: if is_view { "VIEW" } else { "TABLE" }.to_string(),
                children,
            });
        }

        let nodes = by_schema
            .into_iter()
            .map(|(schema, children)| SchemaNode {
                id: format!("db:{schema}"),
                label: schema.clone(),
                kind: SchemaNodeKind::Database,
                schema,
                detail: format!("{} objects", children.len()),
                children,
            })
            .collect();
        Ok(nodes)
    }

    async fn table_metadata(&self, target: &TableTarget) -> Result<TableMetadata> {
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;
        let schema = if target.schema.is_empty() {
            &self.db_name
        } else {
            &target.schema
        };
        let pk_rows: Vec<String> = conn
            .exec(
                "SELECT k.COLUMN_NAME
                 FROM information_schema.TABLE_CONSTRAINTS t
                 JOIN information_schema.KEY_COLUMN_USAGE k
                   ON t.CONSTRAINT_NAME = k.CONSTRAINT_NAME
                  AND t.TABLE_SCHEMA = k.TABLE_SCHEMA
                  AND t.TABLE_NAME = k.TABLE_NAME
                 WHERE t.CONSTRAINT_TYPE = 'PRIMARY KEY'
                   AND t.TABLE_SCHEMA = ? AND t.TABLE_NAME = ?
                 ORDER BY k.ORDINAL_POSITION",
                (schema, &target.table),
            )
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;

        let fk_rows: Vec<(String, String, String, String)> = conn
            .exec(
                "SELECT COLUMN_NAME, REFERENCED_TABLE_SCHEMA, REFERENCED_TABLE_NAME, REFERENCED_COLUMN_NAME
                 FROM information_schema.KEY_COLUMN_USAGE
                 WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ?
                   AND REFERENCED_TABLE_NAME IS NOT NULL",
                (schema, &target.table),
            )
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;

        let foreign_keys = fk_rows
            .into_iter()
            .map(|(from_col, ref_schema, ref_table, ref_col)| ForeignKeyInfo {
                from_col,
                ref_schema,
                ref_table,
                ref_col,
            })
            .collect();

        Ok(TableMetadata {
            primary_keys: pk_rows,
            foreign_keys,
        })
    }

    async fn table_ddl(&self, target: &TableTarget) -> Result<String> {
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;
        let q = if target.schema.is_empty() {
            quote_ident_for(EngineKind::Mysql, &target.table)
        } else {
            format!(
                "{}.{}",
                quote_ident_for(EngineKind::Mysql, &target.schema),
                quote_ident_for(EngineKind::Mysql, &target.table)
            )
        };
        let row: Option<(String, String)> = conn
            .query_first(format!("SHOW CREATE TABLE {q}"))
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;
        Ok(row.map(|(_, ddl)| ddl).unwrap_or_default())
    }

    async fn fetch_table_page(
        &self,
        target: &TableTarget,
        query: &TablePageQuery,
    ) -> Result<QueryResult> {
        let start = Instant::now();
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;
        let qualified = if target.schema.is_empty() {
            quote_ident_for(EngineKind::Mysql, &target.table)
        } else {
            format!(
                "{}.{}",
                quote_ident_for(EngineKind::Mysql, &target.schema),
                quote_ident_for(EngineKind::Mysql, &target.table)
            )
        };
        let where_clause = if query.filter.trim().is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", query.filter.trim())
        };
        let order_clause = match query.sort_col.as_deref() {
            Some(col) if !col.trim().is_empty() => format!(
                " ORDER BY {} {}",
                quote_ident_for(EngineKind::Mysql, col),
                if query.sort_asc { "ASC" } else { "DESC" }
            ),
            _ => String::new(),
        };
        let page_size = query.page_size.max(1);
        let offset = query.page.saturating_sub(1) * page_size;
        let count_sql = format!("SELECT COUNT(*) FROM {qualified}{where_clause}");
        let total_rows: usize = conn
            .query_first::<u64, _>(&count_sql)
            .await
            .ok()
            .flatten()
            .unwrap_or(0) as usize;
        let sql = format!(
            "SELECT * FROM {qualified}{where_clause}{order_clause} LIMIT {page_size} OFFSET {offset}"
        );
        let rows: Vec<Row> = conn
            .query(&sql)
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;
        let mut res = convert_mysql_rows(rows, start.elapsed().as_millis() as u64);
        res.total_rows = Some(total_rows);
        Ok(res)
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
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;
        let mut results = Vec::new();
        for stmt_sql in statements {
            if cancel.is_cancelled() {
                return Err(KDataError::Cancelled);
            }
            let is_write = is_write_statement(&stmt_sql);
            if self.read_only && is_write {
                return Err(KDataError::InvalidInput(
                    "Connection is Read-Only; write statements are blocked.".into(),
                ));
            }
            let start = Instant::now();
            if !is_write {
                let rows: Vec<Row> = conn
                    .query(&stmt_sql)
                    .await
                    .map_err(|e| KDataError::Mysql(e.to_string()))?;
                results.push(convert_mysql_rows(rows, start.elapsed().as_millis() as u64));
            } else {
                conn.query_drop(&stmt_sql)
                    .await
                    .map_err(|e| KDataError::Mysql(e.to_string()))?;
                let affected = conn.affected_rows();
                results.push(QueryResult {
                    columns: Vec::new(),
                    rows: Vec::new(),
                    elapsed_ms: start.elapsed().as_millis() as u64,
                    affected_rows: Some(affected),
                    total_rows: None,
                    messages: vec![format!("{affected} row(s) affected")],
                });
            }
        }
        Ok(results)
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
        let stmts = generate_mutation_sql(EngineKind::Mysql, target, mutations);
        if stmts.is_empty() {
            return Ok(0);
        }
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;
        conn.query_drop("START TRANSACTION")
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;
        let mut total = 0u64;
        for sql in stmts {
            match conn.query_drop(&sql).await {
                Ok(()) => total += conn.affected_rows(),
                Err(e) => {
                    let _ = conn.query_drop("ROLLBACK").await;
                    return Err(KDataError::Mysql(e.to_string()));
                }
            }
        }
        conn.query_drop("COMMIT")
            .await
            .map_err(|e| KDataError::Mysql(e.to_string()))?;
        Ok(total)
    }
}
