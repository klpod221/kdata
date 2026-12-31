// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::time::Instant;

use async_trait::async_trait;
use redis::aio::MultiplexedConnection;
use redis::{Client, Value};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

use crate::driver::DatabaseDriver;
use crate::error::{KDataError, Result};
use crate::models::{
    CellValue, ColumnMeta, ConnectionConfig, ConnectionSecret, QueryResult, RowMutation,
    SchemaNode, SchemaNodeKind, ServerInfo, SslMode, TableMetadata, TablePageQuery, TableTarget,
};

pub struct RedisDriver {
    conn: Mutex<MultiplexedConnection>,
    read_only: bool,
    db_index: u32,
}

impl RedisDriver {
    pub async fn connect(config: &ConnectionConfig, secret: &ConnectionSecret) -> Result<Self> {
        let scheme = if matches!(
            config.ssl_mode,
            SslMode::Require | SslMode::VerifyCa | SslMode::VerifyFull
        ) {
            "rediss"
        } else {
            "redis"
        };
        let host = if config.host.trim().is_empty() {
            "127.0.0.1"
        } else {
            config.host.trim()
        };
        let port = if config.port == 0 { 6379 } else { config.port };
        let db_index = config.database.trim().parse::<u32>().unwrap_or(0);

        let auth = if !secret.password.is_empty() {
            if config.username.is_empty() {
                format!(":{}@", secret.password)
            } else {
                format!("{}:{}@", config.username, secret.password)
            }
        } else {
            String::new()
        };
        let url = format!("{scheme}://{auth}{host}:{port}/{db_index}");
        let client = Client::open(url).map_err(|e| KDataError::Redis(e.to_string()))?;
        let conn = client
            .get_multiplexed_async_connection()
            .await
            .map_err(|e| KDataError::Redis(e.to_string()))?;

        Ok(Self {
            conn: Mutex::new(conn),
            read_only: config.read_only,
            db_index,
        })
    }
}

pub fn tokenize_redis_command(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut chars = input.chars().peekable();
    let mut in_quote: Option<char> = None;

    while let Some(c) = chars.next() {
        if let Some(q) = in_quote {
            if c == q {
                in_quote = None;
            } else if c == '\\' {
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
            } else {
                cur.push(c);
            }
            continue;
        }
        match c {
            '"' | '\'' => in_quote = Some(c),
            w if w.is_whitespace() => {
                if !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

pub fn build_redis_key_tree(keys: &[String]) -> Vec<SchemaNode> {
    #[derive(Default)]
    struct Group {
        children: BTreeMap<String, Group>,
        full_key: Option<String>,
    }

    let mut root = Group::default();
    for key in keys {
        let parts: Vec<&str> = key.split(':').collect();
        let mut node = &mut root;
        for (idx, part) in parts.iter().enumerate() {
            node = node.children.entry((*part).to_string()).or_default();
            if idx + 1 == parts.len() {
                node.full_key = Some(key.clone());
            }
        }
    }

    fn convert(map: BTreeMap<String, Group>, prefix: &str) -> Vec<SchemaNode> {
        map.into_iter()
            .map(|(name, grp)| {
                let id = if prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{prefix}:{name}")
                };
                if let Some(full) = grp.full_key
                    && grp.children.is_empty()
                {
                    SchemaNode {
                        id: format!("key:{full}"),
                        label: full,
                        kind: SchemaNodeKind::Table,
                        schema: "key".to_string(),
                        detail: "KEY".to_string(),
                        children: Vec::new(),
                    }
                } else {
                    let children = convert(grp.children, &id);
                    SchemaNode {
                        id: format!("prefix:{id}"),
                        label: name,
                        kind: SchemaNodeKind::Schema,
                        schema: "prefix".to_string(),
                        detail: format!("{} items", children.len()),
                        children,
                    }
                }
            })
            .collect()
    }

    convert(root.children, "")
}

fn redis_val_to_str(val: &Value) -> String {
    match val {
        Value::Nil => "(nil)".to_string(),
        Value::Int(i) => i.to_string(),
        Value::BulkString(b) => String::from_utf8_lossy(b).into_owned(),
        Value::SimpleString(s) => s.clone(),
        Value::Okay => "OK".to_string(),
        Value::Double(f) => f.to_string(),
        Value::Boolean(b) => b.to_string(),
        Value::Array(items) => items
            .iter()
            .map(redis_val_to_str)
            .collect::<Vec<_>>()
            .join(", "),
        other => format!("{other:?}"),
    }
}

fn is_redis_write_cmd(cmd: &str) -> bool {
    let upper = cmd.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "SET" | "SETEX"
            | "PSETEX"
            | "MSET"
            | "DEL"
            | "UNLINK"
            | "FLUSHDB"
            | "FLUSHALL"
            | "HSET"
            | "HDEL"
            | "LPUSH"
            | "RPUSH"
            | "LPOP"
            | "RPOP"
            | "SADD"
            | "SREM"
            | "ZADD"
            | "ZREM"
            | "EXPIRE"
            | "PERSIST"
            | "RENAME"
    )
}

#[async_trait]
impl DatabaseDriver for RedisDriver {
    async fn test_connection(&self) -> Result<ServerInfo> {
        let start = Instant::now();
        let mut conn = self.conn.lock().await;
        let info: String = redis::cmd("INFO")
            .arg("server")
            .query_async(&mut *conn)
            .await
            .map_err(|e| KDataError::Redis(e.to_string()))?;
        let version = info
            .lines()
            .find_map(|l| l.strip_prefix("redis_version:"))
            .map(|v| format!("Redis {}", v.trim()))
            .unwrap_or_else(|| "Redis".to_string());
        Ok(ServerInfo {
            version,
            latency_ms: start.elapsed().as_millis() as u64,
        })
    }

    async fn list_schema_tree(&self) -> Result<Vec<SchemaNode>> {
        let mut conn = self.conn.lock().await;
        let (_, mut keys): (u64, Vec<String>) = redis::cmd("SCAN")
            .arg(0)
            .arg("COUNT")
            .arg(200)
            .query_async(&mut *conn)
            .await
            .map_err(|e| KDataError::Redis(e.to_string()))?;
        keys.sort();
        let children = build_redis_key_tree(&keys);
        Ok(vec![SchemaNode {
            id: format!("redis:db{}", self.db_index),
            label: format!("db{}", self.db_index),
            kind: SchemaNodeKind::Database,
            schema: "redis".to_string(),
            detail: format!("{} keys", keys.len()),
            children,
        }])
    }

    async fn table_metadata(&self, _target: &TableTarget) -> Result<TableMetadata> {
        Ok(TableMetadata::default())
    }

    async fn table_ddl(&self, target: &TableTarget) -> Result<String> {
        let mut conn = self.conn.lock().await;
        let key = &target.table;
        let ktype: String = redis::cmd("TYPE")
            .arg(key)
            .query_async(&mut *conn)
            .await
            .map_err(|e| KDataError::Redis(e.to_string()))?;
        let ttl: i64 = redis::cmd("TTL")
            .arg(key)
            .query_async(&mut *conn)
            .await
            .unwrap_or(-1);
        let mem: Option<i64> = redis::cmd("MEMORY")
            .arg("USAGE")
            .arg(key)
            .query_async(&mut *conn)
            .await
            .ok();
        Ok(format!(
            "KEY: {key}\nTYPE: {ktype}\nTTL: {ttl}s\nMEMORY: {} bytes",
            mem.unwrap_or(0)
        ))
    }

    async fn fetch_table_page(
        &self,
        target: &TableTarget,
        _query: &TablePageQuery,
    ) -> Result<QueryResult> {
        let start = Instant::now();
        let mut conn = self.conn.lock().await;
        let key = &target.table;
        let ktype: String = redis::cmd("TYPE")
            .arg(key)
            .query_async(&mut *conn)
            .await
            .map_err(|e| KDataError::Redis(e.to_string()))?;
        let ttl: i64 = redis::cmd("TTL")
            .arg(key)
            .query_async(&mut *conn)
            .await
            .unwrap_or(-1);

        let (columns, rows) = match ktype.as_str() {
            "string" => {
                let val: Option<String> = redis::cmd("GET")
                    .arg(key)
                    .query_async(&mut *conn)
                    .await
                    .ok();
                (
                    vec![
                        ColumnMeta::new("key", "text"),
                        ColumnMeta::new("type", "text"),
                        ColumnMeta::new("ttl", "int"),
                        ColumnMeta::new("value", "text"),
                    ],
                    vec![vec![
                        CellValue::Text(key.clone()),
                        CellValue::Text("string".into()),
                        CellValue::Int(ttl),
                        val.map_or(CellValue::Null, CellValue::Text),
                    ]],
                )
            }
            "hash" => {
                let pairs: Vec<(String, String)> = redis::cmd("HGETALL")
                    .arg(key)
                    .query_async(&mut *conn)
                    .await
                    .unwrap_or_default();
                (
                    vec![
                        ColumnMeta::new("field", "text"),
                        ColumnMeta::new("value", "text"),
                    ],
                    pairs
                        .into_iter()
                        .map(|(f, v)| vec![CellValue::Text(f), CellValue::Text(v)])
                        .collect(),
                )
            }
            "list" => {
                let items: Vec<String> = redis::cmd("LRANGE")
                    .arg(key)
                    .arg(0)
                    .arg(200)
                    .query_async(&mut *conn)
                    .await
                    .unwrap_or_default();
                (
                    vec![
                        ColumnMeta::new("index", "int"),
                        ColumnMeta::new("value", "text"),
                    ],
                    items
                        .into_iter()
                        .enumerate()
                        .map(|(i, v)| vec![CellValue::Int(i as i64), CellValue::Text(v)])
                        .collect(),
                )
            }
            "set" => {
                let items: Vec<String> = redis::cmd("SMEMBERS")
                    .arg(key)
                    .query_async(&mut *conn)
                    .await
                    .unwrap_or_default();
                (
                    vec![ColumnMeta::new("member", "text")],
                    items.into_iter().map(|m| vec![CellValue::Text(m)]).collect(),
                )
            }
            "zset" => {
                let items: Vec<(String, f64)> = redis::cmd("ZRANGE")
                    .arg(key)
                    .arg(0)
                    .arg(200)
                    .arg("WITHSCORES")
                    .query_async(&mut *conn)
                    .await
                    .unwrap_or_default();
                (
                    vec![
                        ColumnMeta::new("member", "text"),
                        ColumnMeta::new("score", "float"),
                    ],
                    items
                        .into_iter()
                        .map(|(m, s)| vec![CellValue::Text(m), CellValue::Float(s)])
                        .collect(),
                )
            }
            _ => (
                vec![ColumnMeta::new("key", "text"), ColumnMeta::new("type", "text")],
                vec![vec![CellValue::Text(key.clone()), CellValue::Text(ktype)]],
            ),
        };

        let total = rows.len();
        Ok(QueryResult {
            columns,
            rows,
            elapsed_ms: start.elapsed().as_millis() as u64,
            affected_rows: None,
            total_rows: Some(total),
            messages: Vec::new(),
        })
    }

    async fn execute_sql(
        &self,
        sql: &str,
        cancel: CancellationToken,
    ) -> Result<Vec<QueryResult>> {
        let mut results = Vec::new();
        let mut conn = self.conn.lock().await;
        for line in sql.lines() {
            if cancel.is_cancelled() {
                return Err(KDataError::Cancelled);
            }
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("--") {
                continue;
            }
            let tokens = tokenize_redis_command(trimmed);
            if tokens.is_empty() {
                continue;
            }
            if self.read_only && is_redis_write_cmd(&tokens[0]) {
                return Err(KDataError::InvalidInput(format!(
                    "Connection is Read-Only; Redis command '{}' is blocked.",
                    tokens[0]
                )));
            }
            let start = Instant::now();
            let mut cmd = redis::cmd(&tokens[0]);
            for arg in &tokens[1..] {
                cmd.arg(arg);
            }
            let val: Value = cmd
                .query_async(&mut *conn)
                .await
                .map_err(|e| KDataError::Redis(e.to_string()))?;
            let rows = match &val {
                Value::Array(items) => items
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        vec![
                            CellValue::Int(i as i64),
                            CellValue::Text(redis_val_to_str(v)),
                        ]
                    })
                    .collect(),
                _ => vec![vec![CellValue::Int(0), CellValue::Text(redis_val_to_str(&val))]],
            };
            results.push(QueryResult {
                columns: vec![
                    ColumnMeta::new("index", "int"),
                    ColumnMeta::new("value", "text"),
                ],
                rows,
                elapsed_ms: start.elapsed().as_millis() as u64,
                affected_rows: None,
                total_rows: None,
                messages: vec![format!("OK: {}", tokens[0])],
            });
        }
        Ok(results)
    }

    async fn apply_mutations(
        &self,
        target: &TableTarget,
        mutations: &[RowMutation],
    ) -> Result<u64> {
        if self.read_only {
            return Err(KDataError::InvalidInput("Connection is Read-Only".into()));
        }
        let mut conn = self.conn.lock().await;
        let mut affected = 0u64;
        for m in mutations {
            match m {
                RowMutation::Delete { .. } => {
                    let n: u64 = redis::cmd("DEL")
                        .arg(&target.table)
                        .query_async(&mut *conn)
                        .await
                        .map_err(|e| KDataError::Redis(e.to_string()))?;
                    affected += n;
                }
                RowMutation::Update { changes, .. } => {
                    for (col, val) in changes {
                        if col == "value" {
                            redis::cmd("SET")
                                .arg(&target.table)
                                .arg(val.to_display_string().unwrap_or_default())
                                .query_async::<()>(&mut *conn)
                                .await
                                .map_err(|e| KDataError::Redis(e.to_string()))?;
                            affected += 1;
                        }
                    }
                }
                RowMutation::Insert { .. } => {}
            }
        }
        Ok(affected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_redis_cli_and_groups_key_tree() {
        let toks = tokenize_redis_command("SET \"user:1\" 'hello world'");
        assert_eq!(toks, vec!["SET", "user:1", "hello world"]);

        let tree = build_redis_key_tree(&[
            "user:1".into(),
            "user:2".into(),
            "session:abc".into(),
        ]);
        assert_eq!(tree.len(), 2);
        assert_eq!(tree[0].label, "session");
        assert_eq!(tree[1].label, "user");
        assert_eq!(tree[1].children.len(), 2);
    }
}
