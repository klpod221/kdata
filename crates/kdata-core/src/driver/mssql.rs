// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::time::Instant;

use async_trait::async_trait;
use chrono::{NaiveDate, NaiveDateTime};
use tiberius::{AuthMethod, Client, ColumnData, Config, EncryptionLevel, Row};
use tokio::net::TcpStream;
use tokio::sync::Mutex;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};
use tokio_util::sync::CancellationToken;

use crate::driver::{DatabaseDriver, split_sql_statements};
use crate::error::{KDataError, Result};
use crate::models::{
    CellValue, ColumnMeta, ConnectionConfig, ConnectionSecret, EngineKind, ForeignKeyInfo,
    QueryResult, RowMutation, SchemaNode, SchemaNodeKind, ServerInfo, SslMode, TableMetadata,
    TablePageQuery, TableTarget, generate_mutation_sql, quote_ident_for,
};
use crate::safety::is_write_statement;

pub struct MssqlDriver {
    client: Mutex<Client<Compat<TcpStream>>>,
    read_only: bool,
    db_name: String,
}

impl MssqlDriver {
    pub async fn connect(config: &ConnectionConfig, secret: &ConnectionSecret) -> Result<Self> {
        let mut cfg = Config::new();
        let host = if config.host.trim().is_empty() {
            "localhost"
        } else {
            config.host.trim()
        };
        let port = if config.port == 0 { 1433 } else { config.port };
        cfg.host(host);
        cfg.port(port);
        if !config.database.is_empty() {
            cfg.database(&config.database);
        }
        cfg.authentication(AuthMethod::sql_server(&config.username, &secret.password));
        match config.ssl_mode {
            SslMode::Disable => cfg.encryption(EncryptionLevel::NotSupported),
            SslMode::Prefer => {
                cfg.encryption(EncryptionLevel::On);
                cfg.trust_cert();
            }
            SslMode::Require => {
                cfg.encryption(EncryptionLevel::Required);
                cfg.trust_cert();
            }
            SslMode::VerifyCa | SslMode::VerifyFull => {
                cfg.encryption(EncryptionLevel::Required);
                if !config.ssl_ca_path.trim().is_empty() {
                    cfg.trust_cert_ca(config.ssl_ca_path.trim());
                }
            }
        }

        let tcp = TcpStream::connect(cfg.get_addr())
            .await
            .map_err(|e| KDataError::Mssql(format!("TCP connect failed: {e}")))?;
        tcp.set_nodelay(true)
            .map_err(|e| KDataError::Mssql(e.to_string()))?;
        let client = Client::connect(cfg, tcp.compat_write())
            .await
            .map_err(|e| KDataError::Mssql(format!("TDS connect failed: {e}")))?;

        Ok(Self {
            client: Mutex::new(client),
            read_only: config.read_only,
            db_name: if config.database.is_empty() {
                "master".to_string()
            } else {
                config.database.clone()
            },
        })
    }
}

fn mssql_cell(row: &Row, idx: usize) -> CellValue {
    match row.try_get::<&str, usize>(idx) {
        Ok(Some(s)) => return CellValue::Text(s.to_string()),
        Ok(None) => return CellValue::Null,
        Err(_) => {}
    }
    if let Ok(v) = row.try_get::<i64, usize>(idx) {
        return v.map_or(CellValue::Null, CellValue::Int);
    }
    if let Ok(v) = row.try_get::<i32, usize>(idx) {
        return v.map_or(CellValue::Null, |n| CellValue::Int(i64::from(n)));
    }
    if let Ok(v) = row.try_get::<i16, usize>(idx) {
        return v.map_or(CellValue::Null, |n| CellValue::Int(i64::from(n)));
    }
    if let Ok(v) = row.try_get::<bool, usize>(idx) {
        return v.map_or(CellValue::Null, CellValue::Bool);
    }
    if let Ok(v) = row.try_get::<f64, usize>(idx) {
        return v.map_or(CellValue::Null, CellValue::Float);
    }
    if let Ok(v) = row.try_get::<f32, usize>(idx) {
        return v.map_or(CellValue::Null, |f| CellValue::Float(f64::from(f)));
    }
    if let Ok(v) = row.try_get::<NaiveDateTime, usize>(idx) {
        return v.map_or(CellValue::Null, |d| CellValue::Text(d.to_string()));
    }
    if let Ok(v) = row.try_get::<NaiveDate, usize>(idx) {
        return v.map_or(CellValue::Null, |d| CellValue::Text(d.to_string()));
    }
    if let Ok(v) = row.try_get::<&[u8], usize>(idx) {
        return v.map_or(CellValue::Null, |b| CellValue::Bytes(b.to_vec()));
    }
    match row.cells().nth(idx) {
        Some((_, ColumnData::U8(Some(b)))) => CellValue::Int(i64::from(*b)),
        Some((_, ColumnData::Guid(Some(g)))) => CellValue::Text(g.to_string()),
        _ => CellValue::Null,
    }
}

fn convert_mssql_rows(rows: Vec<Row>, elapsed_ms: u64) -> QueryResult {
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
        .map(|c| ColumnMeta::new(c.name(), format!("{:?}", c.column_type())))
        .collect();
    let converted: Vec<Vec<CellValue>> = rows
        .iter()
        .map(|row| (0..columns.len()).map(|i| mssql_cell(row, i)).collect())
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
impl DatabaseDriver for MssqlDriver {
    async fn test_connection(&self) -> Result<ServerInfo> {
        let start = Instant::now();
        let mut client = self.client.lock().await;
        let stream = client
            .simple_query("SELECT @@VERSION")
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?;
        let row = stream
            .into_row()
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?;
        let ver = row
            .and_then(|r| r.try_get::<&str, usize>(0).ok().flatten().map(str::to_string))
            .unwrap_or_else(|| "SQL Server".to_string());
        let short = ver.lines().next().unwrap_or(&ver).trim().to_string();
        Ok(ServerInfo {
            version: short,
            latency_ms: start.elapsed().as_millis() as u64,
        })
    }

    async fn list_schema_tree(&self) -> Result<Vec<SchemaNode>> {
        let mut client = self.client.lock().await;
        let table_rows = client
            .simple_query(
                "SELECT TABLE_SCHEMA, TABLE_NAME, TABLE_TYPE
                 FROM INFORMATION_SCHEMA.TABLES
                 ORDER BY TABLE_SCHEMA, TABLE_TYPE, TABLE_NAME",
            )
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?
            .into_first_result()
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?;

        let col_rows = client
            .simple_query(
                "SELECT TABLE_SCHEMA, TABLE_NAME, COLUMN_NAME, DATA_TYPE
                 FROM INFORMATION_SCHEMA.COLUMNS
                 ORDER BY TABLE_SCHEMA, TABLE_NAME, ORDINAL_POSITION",
            )
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?
            .into_first_result()
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?;

        let mut cols_by_table: BTreeMap<(String, String), Vec<SchemaNode>> = BTreeMap::new();
        for row in col_rows {
            let schema = row.get::<&str, _>(0).unwrap_or("dbo").to_string();
            let table = row.get::<&str, _>(1).unwrap_or("").to_string();
            let col = row.get::<&str, _>(2).unwrap_or("").to_string();
            let dtype = row.get::<&str, _>(3).unwrap_or("").to_string();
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
            let schema = row.get::<&str, _>(0).unwrap_or("dbo").to_string();
            let table = row.get::<&str, _>(1).unwrap_or("").to_string();
            let ttype = row.get::<&str, _>(2).unwrap_or("BASE TABLE").to_string();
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
            schema: "dbo".to_string(),
            detail: "MSSQL".to_string(),
            children: schemas,
        }])
    }

    async fn table_metadata(&self, target: &TableTarget) -> Result<TableMetadata> {
        let mut client = self.client.lock().await;
        let schema = if target.schema.is_empty() {
            "dbo"
        } else {
            &target.schema
        };
        let pk_rows = client
            .query(
                "SELECT kcu.COLUMN_NAME
                 FROM INFORMATION_SCHEMA.TABLE_CONSTRAINTS tc
                 JOIN INFORMATION_SCHEMA.KEY_COLUMN_USAGE kcu
                   ON tc.CONSTRAINT_NAME = kcu.CONSTRAINT_NAME
                  AND tc.TABLE_SCHEMA = kcu.TABLE_SCHEMA
                 WHERE tc.CONSTRAINT_TYPE = 'PRIMARY KEY'
                   AND tc.TABLE_SCHEMA = @P1 AND tc.TABLE_NAME = @P2
                 ORDER BY kcu.ORDINAL_POSITION",
                &[&schema, &target.table],
            )
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?
            .into_first_result()
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?;
        let primary_keys = pk_rows
            .into_iter()
            .filter_map(|r| r.get::<&str, _>(0).map(str::to_string))
            .collect();

        let fk_rows = client
            .query(
                "SELECT cp.name, rs.name, rt.name, cr.name
                 FROM sys.foreign_keys fk
                 JOIN sys.foreign_key_columns fkc ON fk.object_id = fkc.constraint_object_id
                 JOIN sys.tables pt ON fkc.parent_object_id = pt.object_id
                 JOIN sys.schemas ps ON pt.schema_id = ps.schema_id
                 JOIN sys.columns cp ON fkc.parent_object_id = cp.object_id AND fkc.parent_column_id = cp.column_id
                 JOIN sys.tables rt ON fkc.referenced_object_id = rt.object_id
                 JOIN sys.schemas rs ON rt.schema_id = rs.schema_id
                 JOIN sys.columns cr ON fkc.referenced_object_id = cr.object_id AND fkc.referenced_column_id = cr.column_id
                 WHERE ps.name = @P1 AND pt.name = @P2",
                &[&schema, &target.table],
            )
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?
            .into_first_result()
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?;
        let foreign_keys = fk_rows
            .into_iter()
            .filter_map(|r| {
                Some(ForeignKeyInfo {
                    from_col: r.get::<&str, _>(0)?.to_string(),
                    ref_schema: r.get::<&str, _>(1)?.to_string(),
                    ref_table: r.get::<&str, _>(2)?.to_string(),
                    ref_col: r.get::<&str, _>(3)?.to_string(),
                })
            })
            .collect();

        Ok(TableMetadata {
            primary_keys,
            foreign_keys,
        })
    }

    async fn table_ddl(&self, target: &TableTarget) -> Result<String> {
        let mut client = self.client.lock().await;
        let schema = if target.schema.is_empty() {
            "dbo"
        } else {
            &target.schema
        };
        let rows = client
            .query(
                "SELECT COLUMN_NAME, DATA_TYPE, IS_NULLABLE
                 FROM INFORMATION_SCHEMA.COLUMNS
                 WHERE TABLE_SCHEMA = @P1 AND TABLE_NAME = @P2
                 ORDER BY ORDINAL_POSITION",
                &[&schema, &target.table],
            )
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?
            .into_first_result()
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?;
        let lines: Vec<String> = rows
            .into_iter()
            .map(|r| {
                let name = r.get::<&str, _>(0).unwrap_or("");
                let dtype = r.get::<&str, _>(1).unwrap_or("");
                let nullable = if r.get::<&str, _>(2) == Some("NO") {
                    " NOT NULL"
                } else {
                    ""
                };
                format!("    [{name}] {dtype}{nullable}")
            })
            .collect();
        Ok(format!(
            "CREATE TABLE [{schema}].[{}] (\n{}\n);",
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
        let mut client = self.client.lock().await;
        let qualified = if target.schema.is_empty() {
            quote_ident_for(EngineKind::Mssql, &target.table)
        } else {
            format!(
                "{}.{}",
                quote_ident_for(EngineKind::Mssql, &target.schema),
                quote_ident_for(EngineKind::Mssql, &target.table)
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
                quote_ident_for(EngineKind::Mssql, col),
                if query.sort_asc { "ASC" } else { "DESC" }
            ),
            _ => " ORDER BY (SELECT NULL)".to_string(),
        };
        let page_size = query.page_size.max(1);
        let offset = query.page.saturating_sub(1) * page_size;

        let count_sql = format!("SELECT COUNT_BIG(*) FROM {qualified}{where_clause}");
        let count_res = client
            .simple_query(&count_sql)
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?
            .into_row()
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?;
        let total_rows = count_res
            .and_then(|r| r.try_get::<i64, _>(0).ok().flatten())
            .map(|n| n.max(0) as usize)
            .unwrap_or(0);

        let sql = format!(
            "SELECT * FROM {qualified}{where_clause}{order_clause} OFFSET {offset} ROWS FETCH NEXT {page_size} ROWS ONLY"
        );
        let rows = client
            .simple_query(&sql)
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?
            .into_first_result()
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?;
        let mut res = convert_mssql_rows(rows, start.elapsed().as_millis() as u64);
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
        let mut client = self.client.lock().await;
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
                let rows = client
                    .simple_query(&stmt_sql)
                    .await
                    .map_err(|e| KDataError::Mssql(e.to_string()))?
                    .into_first_result()
                    .await
                    .map_err(|e| KDataError::Mssql(e.to_string()))?;
                results.push(convert_mssql_rows(rows, start.elapsed().as_millis() as u64));
            } else {
                let res = client
                    .execute(&stmt_sql, &[])
                    .await
                    .map_err(|e| KDataError::Mssql(e.to_string()))?;
                let affected = res.total();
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
        let stmts = generate_mutation_sql(EngineKind::Mssql, target, mutations);
        if stmts.is_empty() {
            return Ok(0);
        }
        let mut client = self.client.lock().await;
        client
            .execute("BEGIN TRANSACTION", &[])
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?;
        let mut total = 0u64;
        for sql in stmts {
            match client.execute(&sql, &[]).await {
                Ok(res) => total += res.total(),
                Err(e) => {
                    let _ = client.execute("ROLLBACK TRANSACTION", &[]).await;
                    return Err(KDataError::Mssql(e.to_string()));
                }
            }
        }
        client
            .execute("COMMIT TRANSACTION", &[])
            .await
            .map_err(|e| KDataError::Mssql(e.to_string()))?;
        Ok(total)
    }
}
