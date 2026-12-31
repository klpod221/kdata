// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufReader;
use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use rustls::{ClientConfig, RootCertStore};
use tokio_postgres::types::Type;
use tokio_postgres::{CancelToken, Client, NoTls, Row};
use tokio_postgres_rustls::MakeRustlsConnect;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::driver::{DatabaseDriver, quote_ident, split_sql_statements};
use crate::error::{KDataError, Result};
use crate::models::{
    CellValue, ColumnMeta, ConnectionConfig, ConnectionSecret, EngineKind, ForeignKeyInfo,
    QueryResult, RowMutation, SchemaNode, SchemaNodeKind, ServerInfo, SslMode, TableMetadata,
    TablePageQuery, TableTarget, generate_mutation_sql,
};
use crate::safety::is_write_statement;

pub struct PostgresDriver {
    client: Arc<Client>,
    cancel_token: CancelToken,
    read_only: bool,
    db_name: String,
}

fn build_root_store(ca_path: &str) -> Result<RootCertStore> {
    let mut root_store = RootCertStore::empty();
    let trimmed = ca_path.trim();
    if !trimmed.is_empty() {
        let file = File::open(trimmed)
            .map_err(|e| KDataError::Connection(format!("Failed to open SSL CA file: {e}")))?;
        let mut reader = BufReader::new(file);
        for cert in rustls_pemfile::certs(&mut reader) {
            let der = cert.map_err(|e| KDataError::Connection(format!("Invalid CA PEM: {e}")))?;
            root_store
                .add(der)
                .map_err(|e| KDataError::Connection(format!("Failed to add CA cert: {e}")))?;
        }
    } else {
        root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    }
    Ok(root_store)
}

impl PostgresDriver {
    pub async fn connect(config: &ConnectionConfig, secret: &ConnectionSecret) -> Result<Self> {
        let mut pg_cfg = tokio_postgres::Config::new();
        pg_cfg.host(&config.host);
        pg_cfg.port(if config.port == 0 { 5432 } else { config.port });
        if !config.database.is_empty() {
            pg_cfg.dbname(&config.database);
        }
        if !config.username.is_empty() {
            pg_cfg.user(&config.username);
        }
        if !secret.password.is_empty() {
            pg_cfg.password(&secret.password);
        }

        let client = match config.ssl_mode {
            SslMode::Disable => {
                let (client, connection) = pg_cfg.connect(NoTls).await?;
                tokio::spawn(async move {
                    if let Err(e) = connection.await {
                        log::warn!("PostgreSQL connection error: {e}");
                    }
                });
                client
            }
            SslMode::Prefer | SslMode::Require | SslMode::VerifyCa | SslMode::VerifyFull => {
                let root_store = build_root_store(&config.ssl_ca_path)?;
                let tls_config = ClientConfig::builder_with_provider(
                    rustls::crypto::aws_lc_rs::default_provider().into(),
                )
                .with_safe_default_protocol_versions()
                .map_err(|e| KDataError::Connection(e.to_string()))?
                .with_root_certificates(root_store)
                .with_no_client_auth();
                let tls = MakeRustlsConnect::new(tls_config);
                match pg_cfg.connect(tls).await {
                    Ok((client, connection)) => {
                        tokio::spawn(async move {
                            if let Err(e) = connection.await {
                                log::warn!("PostgreSQL TLS connection error: {e}");
                            }
                        });
                        client
                    }
                    Err(err) if config.ssl_mode == SslMode::Prefer => {
                        log::info!("PostgreSQL TLS failed ({err}); falling back to plain TCP");
                        let (client, connection) = pg_cfg.connect(NoTls).await?;
                        tokio::spawn(async move {
                            if let Err(e) = connection.await {
                                log::warn!("PostgreSQL connection error: {e}");
                            }
                        });
                        client
                    }
                    Err(err) => return Err(KDataError::Postgres(err)),
                }
            }
        };

        let cancel_token = client.cancel_token();
        Ok(Self {
            client: Arc::new(client),
            cancel_token,
            read_only: config.read_only,
            db_name: if config.database.is_empty() {
                "postgres".to_string()
            } else {
                config.database.clone()
            },
        })
    }
}

fn pg_cell(row: &Row, idx: usize, ty: &Type) -> CellValue {
    match *ty {
        Type::BOOL => row
            .try_get::<_, Option<bool>>(idx)
            .ok()
            .flatten()
            .map_or(CellValue::Null, CellValue::Bool),
        Type::INT2 => row
            .try_get::<_, Option<i16>>(idx)
            .ok()
            .flatten()
            .map_or(CellValue::Null, |v| CellValue::Int(i64::from(v))),
        Type::INT4 => row
            .try_get::<_, Option<i32>>(idx)
            .ok()
            .flatten()
            .map_or(CellValue::Null, |v| CellValue::Int(i64::from(v))),
        Type::INT8 => row
            .try_get::<_, Option<i64>>(idx)
            .ok()
            .flatten()
            .map_or(CellValue::Null, CellValue::Int),
        Type::FLOAT4 => row
            .try_get::<_, Option<f32>>(idx)
            .ok()
            .flatten()
            .map_or(CellValue::Null, |v| CellValue::Float(f64::from(v))),
        Type::FLOAT8 => row
            .try_get::<_, Option<f64>>(idx)
            .ok()
            .flatten()
            .map_or(CellValue::Null, CellValue::Float),
        Type::UUID => row
            .try_get::<_, Option<Uuid>>(idx)
            .ok()
            .flatten()
            .map_or(CellValue::Null, |v| CellValue::Text(v.to_string())),
        Type::JSON | Type::JSONB => row
            .try_get::<_, Option<serde_json::Value>>(idx)
            .ok()
            .flatten()
            .map_or(CellValue::Null, |v| CellValue::Json(v.to_string())),
        Type::TIMESTAMPTZ => row
            .try_get::<_, Option<DateTime<Utc>>>(idx)
            .ok()
            .flatten()
            .map_or(CellValue::Null, |v| CellValue::Text(v.to_rfc3339())),
        Type::TIMESTAMP => row
            .try_get::<_, Option<NaiveDateTime>>(idx)
            .ok()
            .flatten()
            .map_or(CellValue::Null, |v| CellValue::Text(v.to_string())),
        Type::DATE => row
            .try_get::<_, Option<NaiveDate>>(idx)
            .ok()
            .flatten()
            .map_or(CellValue::Null, |v| CellValue::Text(v.to_string())),
        Type::BYTEA => row
            .try_get::<_, Option<Vec<u8>>>(idx)
            .ok()
            .flatten()
            .map_or(CellValue::Null, CellValue::Bytes),
        _ => match row.try_get::<_, Option<String>>(idx) {
            Ok(Some(s)) => CellValue::Text(s),
            Ok(None) => CellValue::Null,
            Err(_) => CellValue::Text(format!("<{}>", ty.name())),
        },
    }
}

fn convert_pg_rows(rows: Vec<Row>, elapsed_ms: u64) -> QueryResult {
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
        .columns()
        .iter()
        .map(|c| ColumnMeta::new(c.name(), c.type_().name()))
        .collect();
    let converted: Vec<Vec<CellValue>> = rows
        .iter()
        .map(|row| {
            row.columns()
                .iter()
                .enumerate()
                .map(|(idx, col)| pg_cell(row, idx, col.type_()))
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
impl DatabaseDriver for PostgresDriver {
    async fn test_connection(&self) -> Result<ServerInfo> {
        let start = Instant::now();
        let row = self.client.query_one("SELECT version()", &[]).await?;
        let full: String = row.get(0);
        let short = full.split(',').next().unwrap_or(&full).trim().to_string();
        Ok(ServerInfo {
            version: short,
            latency_ms: start.elapsed().as_millis() as u64,
        })
    }

    async fn list_schema_tree(&self) -> Result<Vec<SchemaNode>> {
        let table_rows = self
            .client
            .query(
                "SELECT table_schema, table_name, table_type
                 FROM information_schema.tables
                 WHERE table_schema NOT IN ('pg_catalog', 'information_schema')
                 ORDER BY table_schema, table_type, table_name",
                &[],
            )
            .await?;

        let col_rows = self
            .client
            .query(
                "SELECT table_schema, table_name, column_name, data_type
                 FROM information_schema.columns
                 WHERE table_schema NOT IN ('pg_catalog', 'information_schema')
                 ORDER BY table_schema, table_name, ordinal_position",
                &[],
            )
            .await?;

        let mut cols_by_table: BTreeMap<(String, String), Vec<SchemaNode>> = BTreeMap::new();
        for row in col_rows {
            let schema: String = row.get(0);
            let table: String = row.get(1);
            let col: String = row.get(2);
            let dtype: String = row.get(3);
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
        for row in table_rows {
            let schema: String = row.get(0);
            let table: String = row.get(1);
            let ttype: String = row.get(2);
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

        let schemas = by_schema
            .into_iter()
            .map(|(schema, children)| SchemaNode {
                id: format!("schema:{schema}"),
                label: schema.clone(),
                kind: SchemaNodeKind::Schema,
                schema,
                detail: format!("{} objects", children.len()),
                children,
            })
            .collect();

        Ok(vec![SchemaNode {
            id: format!("db:{}", self.db_name),
            label: self.db_name.clone(),
            kind: SchemaNodeKind::Database,
            schema: "public".to_string(),
            detail: "PostgreSQL".to_string(),
            children: schemas,
        }])
    }

    async fn table_metadata(&self, target: &TableTarget) -> Result<TableMetadata> {
        let schema = if target.schema.is_empty() {
            "public"
        } else {
            &target.schema
        };
        let pk_rows = self
            .client
            .query(
                "SELECT kcu.column_name
                 FROM information_schema.table_constraints tc
                 JOIN information_schema.key_column_usage kcu
                   ON tc.constraint_name = kcu.constraint_name
                  AND tc.table_schema = kcu.table_schema
                 WHERE tc.constraint_type = 'PRIMARY KEY'
                   AND tc.table_schema = $1
                   AND tc.table_name = $2
                 ORDER BY kcu.ordinal_position",
                &[&schema, &target.table],
            )
            .await?;
        let primary_keys: Vec<String> = pk_rows.into_iter().map(|r| r.get(0)).collect();

        let fk_rows = self
            .client
            .query(
                "SELECT kcu.column_name, ccu.table_schema, ccu.table_name, ccu.column_name
                 FROM information_schema.table_constraints tc
                 JOIN information_schema.key_column_usage kcu
                   ON tc.constraint_name = kcu.constraint_name
                  AND tc.table_schema = kcu.table_schema
                 JOIN information_schema.constraint_column_usage ccu
                   ON tc.constraint_name = ccu.constraint_name
                  AND tc.table_schema = ccu.table_schema
                 WHERE tc.constraint_type = 'FOREIGN KEY'
                   AND tc.table_schema = $1
                   AND tc.table_name = $2",
                &[&schema, &target.table],
            )
            .await?;
        let foreign_keys: Vec<ForeignKeyInfo> = fk_rows
            .into_iter()
            .map(|r| ForeignKeyInfo {
                from_col: r.get(0),
                ref_schema: r.get(1),
                ref_table: r.get(2),
                ref_col: r.get(3),
            })
            .collect();

        Ok(TableMetadata {
            primary_keys,
            foreign_keys,
        })
    }

    async fn table_ddl(&self, target: &TableTarget) -> Result<String> {
        let schema = if target.schema.is_empty() {
            "public"
        } else {
            &target.schema
        };
        let cols = self
            .client
            .query(
                "SELECT column_name, data_type, is_nullable, COALESCE(column_default, '')
                 FROM information_schema.columns
                 WHERE table_schema = $1 AND table_name = $2
                 ORDER BY ordinal_position",
                &[&schema, &target.table],
            )
            .await?;
        let mut lines = Vec::new();
        for r in cols {
            let name: String = r.get(0);
            let dtype: String = r.get(1);
            let nullable: String = r.get(2);
            let def: String = r.get(3);
            let null_sql = if nullable == "NO" { " NOT NULL" } else { "" };
            let def_sql = if def.is_empty() {
                String::new()
            } else {
                format!(" DEFAULT {def}")
            };
            lines.push(format!("    \"{name}\" {dtype}{null_sql}{def_sql}"));
        }
        Ok(format!(
            "CREATE TABLE \"{schema}\".\"{}\" (\n{}\n);",
            target.table,
            lines.join(",\n")
        ))
    }

    async fn fetch_table_page(
        &self,
        target: &TableTarget,
        query: &TablePageQuery,
    ) -> Result<QueryResult> {
        let start = Instant::now();
        let qualified = if target.schema.is_empty() {
            quote_ident(&target.table)
        } else {
            format!("{}.{}", quote_ident(&target.schema), quote_ident(&target.table))
        };
        let where_clause = if query.filter.trim().is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", query.filter.trim())
        };
        let order_clause = match query.sort_col.as_deref() {
            Some(col) if !col.trim().is_empty() => format!(
                " ORDER BY {} {}",
                quote_ident(col),
                if query.sort_asc { "ASC" } else { "DESC" }
            ),
            _ => String::new(),
        };
        let page_size = query.page_size.max(1);
        let offset = query.page.saturating_sub(1) * page_size;

        let count_sql = format!("SELECT COUNT(*)::bigint FROM {qualified}{where_clause}");
        let total_rows: usize = self
            .client
            .query_one(&count_sql, &[])
            .await
            .map(|r| r.get::<_, i64>(0).max(0) as usize)
            .unwrap_or(0);

        let sql = format!(
            "SELECT * FROM {qualified}{where_clause}{order_clause} LIMIT {page_size} OFFSET {offset}"
        );
        let rows = self.client.query(&sql, &[]).await?;
        let mut res = convert_pg_rows(rows, start.elapsed().as_millis() as u64);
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

        let cancel_token = self.cancel_token.clone();
        let cancel_watch = cancel.clone();
        let watcher = tokio::spawn(async move {
            cancel_watch.cancelled().await;
            let _ = cancel_token.cancel_query(NoTls).await;
        });

        let mut results = Vec::new();
        for stmt_sql in statements {
            if cancel.is_cancelled() {
                watcher.abort();
                return Err(KDataError::Cancelled);
            }
            let is_write = is_write_statement(&stmt_sql);
            if self.read_only && is_write {
                watcher.abort();
                return Err(KDataError::InvalidInput(
                    "Connection is Read-Only; write statements are blocked.".into(),
                ));
            }
            let start = Instant::now();
            if !is_write {
                let rows = self.client.query(&stmt_sql, &[]).await?;
                results.push(convert_pg_rows(rows, start.elapsed().as_millis() as u64));
            } else {
                let affected = self.client.execute(&stmt_sql, &[]).await?;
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

        watcher.abort();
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
        let stmts = generate_mutation_sql(EngineKind::Postgres, target, mutations);
        if stmts.is_empty() {
            return Ok(0);
        }
        self.client.batch_execute("BEGIN").await?;
        let mut total = 0u64;
        for sql in stmts {
            match self.client.execute(&sql, &[]).await {
                Ok(n) => total += n,
                Err(e) => {
                    let _ = self.client.batch_execute("ROLLBACK").await;
                    return Err(KDataError::Postgres(e));
                }
            }
        }
        self.client.batch_execute("COMMIT").await?;
        Ok(total)
    }
}
