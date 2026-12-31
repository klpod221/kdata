// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;
use std::time::Instant;

use async_trait::async_trait;
use futures_util::TryStreamExt;
use mongodb::bson::{Bson, Document, doc};
use mongodb::options::{ClientOptions, FindOptions};
use mongodb::{Client, Database};
use tokio_util::sync::CancellationToken;

use crate::driver::DatabaseDriver;
use crate::error::{KDataError, Result};
use crate::models::{
    CellValue, ColumnMeta, ConnectionConfig, ConnectionSecret, QueryResult, RowMutation,
    SchemaNode, SchemaNodeKind, ServerInfo, TableMetadata, TablePageQuery, TableTarget,
};

pub struct MongoDriver {
    client: Client,
    db_name: String,
    read_only: bool,
}

impl MongoDriver {
    pub async fn connect(config: &ConnectionConfig, secret: &ConnectionSecret) -> Result<Self> {
        let host = if config.host.trim().is_empty() {
            "127.0.0.1"
        } else {
            config.host.trim()
        };
        let port = if config.port == 0 { 27017 } else { config.port };
        let auth = if !config.username.is_empty() {
            format!("{}:{}@", config.username, secret.password)
        } else {
            String::new()
        };
        let db = if config.database.trim().is_empty() {
            "test"
        } else {
            config.database.trim()
        };
        let uri = format!("mongodb://{auth}{host}:{port}/{db}");
        let opts = ClientOptions::parse(&uri)
            .await
            .map_err(|e| KDataError::Mongo(e.to_string()))?;
        let client = Client::with_options(opts).map_err(|e| KDataError::Mongo(e.to_string()))?;
        Ok(Self {
            client,
            db_name: db.to_string(),
            read_only: config.read_only,
        })
    }

    fn db(&self, name: &str) -> Database {
        if name.trim().is_empty() {
            self.client.database(&self.db_name)
        } else {
            self.client.database(name.trim())
        }
    }
}

fn bson_to_cell(val: &Bson) -> CellValue {
    match val {
        Bson::Null | Bson::Undefined => CellValue::Null,
        Bson::Boolean(b) => CellValue::Bool(*b),
        Bson::Int32(i) => CellValue::Int(i64::from(*i)),
        Bson::Int64(i) => CellValue::Int(*i),
        Bson::Double(f) => CellValue::Float(*f),
        Bson::String(s) => CellValue::Text(s.clone()),
        Bson::ObjectId(oid) => CellValue::Text(oid.to_hex()),
        Bson::DateTime(dt) => CellValue::Text(dt.try_to_rfc3339_string().unwrap_or_default()),
        Bson::Binary(b) => CellValue::Bytes(b.bytes.clone()),
        other => CellValue::Json(other.to_string()),
    }
}

fn docs_to_result(docs: Vec<Document>, elapsed_ms: u64) -> QueryResult {
    let mut col_set = BTreeSet::new();
    for doc in &docs {
        for key in doc.keys() {
            col_set.insert(key.clone());
        }
    }
    let mut col_names: Vec<String> = Vec::with_capacity(col_set.len());
    if col_set.remove("_id") {
        col_names.push("_id".to_string());
    }
    col_names.extend(col_set);

    let columns: Vec<ColumnMeta> = col_names
        .iter()
        .map(|name| ColumnMeta::new(name.clone(), "bson"))
        .collect();
    let rows: Vec<Vec<CellValue>> = docs
        .iter()
        .map(|doc| {
            col_names
                .iter()
                .map(|col| doc.get(col).map_or(CellValue::Null, bson_to_cell))
                .collect()
        })
        .collect();
    QueryResult {
        columns,
        rows,
        elapsed_ms,
        affected_rows: None,
        total_rows: None,
        messages: Vec::new(),
    }
}

#[async_trait]
impl DatabaseDriver for MongoDriver {
    async fn test_connection(&self) -> Result<ServerInfo> {
        let start = Instant::now();
        let res = self
            .db(&self.db_name)
            .run_command(doc! { "buildInfo": 1 })
            .await
            .map_err(|e| KDataError::Mongo(e.to_string()))?;
        let ver = res
            .get_str("version")
            .unwrap_or("unknown")
            .to_string();
        Ok(ServerInfo {
            version: format!("MongoDB {ver}"),
            latency_ms: start.elapsed().as_millis() as u64,
        })
    }

    async fn list_schema_tree(&self) -> Result<Vec<SchemaNode>> {
        let db = self.db(&self.db_name);
        let mut collections = db
            .list_collection_names()
            .await
            .map_err(|e| KDataError::Mongo(e.to_string()))?;
        collections.sort();

        let mut children = Vec::new();
        for name in collections {
            let idx_names = db
                .collection::<Document>(&name)
                .list_index_names()
                .await
                .unwrap_or_default();
            let idxs = idx_names
                .into_iter()
                .map(|iname| SchemaNode {
                    id: format!("idx:{name}:{iname}"),
                    label: iname,
                    kind: SchemaNodeKind::Index,
                    schema: self.db_name.clone(),
                    detail: "INDEX".to_string(),
                    children: Vec::new(),
                })
                .collect();
            children.push(SchemaNode {
                id: format!("coll:{name}"),
                label: name,
                kind: SchemaNodeKind::Table,
                schema: self.db_name.clone(),
                detail: "COLL".to_string(),
                children: idxs,
            });
        }

        Ok(vec![SchemaNode {
            id: format!("mongo:{}", self.db_name),
            label: self.db_name.clone(),
            kind: SchemaNodeKind::Database,
            schema: self.db_name.clone(),
            detail: "MongoDB".to_string(),
            children,
        }])
    }

    async fn table_metadata(&self, _target: &TableTarget) -> Result<TableMetadata> {
        Ok(TableMetadata {
            primary_keys: vec!["_id".to_string()],
            foreign_keys: Vec::new(),
        })
    }

    async fn table_ddl(&self, target: &TableTarget) -> Result<String> {
        let coll = self.db(&target.schema).collection::<Document>(&target.table);
        let names = coll
            .list_index_names()
            .await
            .map_err(|e| KDataError::Mongo(e.to_string()))?;
        Ok(format!(
            "Collection: {}.{}\nIndexes:\n{}",
            self.db_name,
            target.table,
            names.join("\n")
        ))
    }

    async fn fetch_table_page(
        &self,
        target: &TableTarget,
        query: &TablePageQuery,
    ) -> Result<QueryResult> {
        let start = Instant::now();
        let coll = self.db(&target.schema).collection::<Document>(&target.table);
        let filter: Document = if query.filter.trim().is_empty() {
            doc! {}
        } else {
            let val: serde_json::Value = serde_json::from_str(query.filter.trim())
                .map_err(|e| KDataError::InvalidInput(format!("Filter must be valid JSON: {e}")))?;
            mongodb::bson::to_document(&val)
                .map_err(|e| KDataError::InvalidInput(format!("Invalid BSON filter: {e}")))?
        };
        let total = coll
            .count_documents(filter.clone())
            .await
            .unwrap_or(0) as usize;
        let page_size = query.page_size.max(1) as i64;
        let skip = (query.page.saturating_sub(1) as i64 * page_size) as u64;
        let mut opts = FindOptions::builder().skip(skip).limit(page_size).build();
        if let Some(col) = query.sort_col.as_deref().filter(|s| !s.is_empty()) {
            opts.sort = Some(doc! { col: if query.sort_asc { 1 } else { -1 } });
        }
        let docs: Vec<Document> = coll
            .find(filter)
            .with_options(opts)
            .await
            .map_err(|e| KDataError::Mongo(e.to_string()))?
            .try_collect()
            .await
            .map_err(|e| KDataError::Mongo(e.to_string()))?;

        let mut res = docs_to_result(docs, start.elapsed().as_millis() as u64);
        res.total_rows = Some(total);
        Ok(res)
    }

    async fn execute_sql(
        &self,
        sql: &str,
        cancel: CancellationToken,
    ) -> Result<Vec<QueryResult>> {
        if cancel.is_cancelled() {
            return Err(KDataError::Cancelled);
        }
        let trimmed = sql.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let start = Instant::now();
        let val: serde_json::Value = serde_json::from_str(trimmed).map_err(|e| {
            KDataError::InvalidInput(format!("MongoDB expects a JSON command document: {e}"))
        })?;
        let doc = mongodb::bson::to_document(&val)
            .map_err(|e| KDataError::InvalidInput(format!("Invalid BSON command: {e}")))?;

        let is_write = doc.contains_key("insert")
            || doc.contains_key("update")
            || doc.contains_key("delete")
            || doc.contains_key("drop")
            || doc.contains_key("dropDatabase");
        if self.read_only && is_write {
            return Err(KDataError::InvalidInput(
                "Connection is Read-Only; write commands are blocked.".into(),
            ));
        }

        let res = self
            .db(&self.db_name)
            .run_command(doc)
            .await
            .map_err(|e| KDataError::Mongo(e.to_string()))?;
        Ok(vec![docs_to_result(
            vec![res],
            start.elapsed().as_millis() as u64,
        )])
    }

    async fn apply_mutations(
        &self,
        target: &TableTarget,
        mutations: &[RowMutation],
    ) -> Result<u64> {
        if self.read_only {
            return Err(KDataError::InvalidInput("Connection is Read-Only".into()));
        }
        let coll = self.db(&target.schema).collection::<Document>(&target.table);
        let mut affected = 0u64;
        for m in mutations {
            if let RowMutation::Delete { pk_values } = m
                && let Some((_, CellValue::Text(id_str))) = pk_values.iter().find(|(k, _)| k == "_id")
            {
                let filter = if let Ok(oid) = mongodb::bson::oid::ObjectId::parse_str(id_str) {
                    doc! { "_id": oid }
                } else {
                    doc! { "_id": id_str }
                };
                let del = coll
                    .delete_one(filter)
                    .await
                    .map_err(|e| KDataError::Mongo(e.to_string()))?;
                affected += del.deleted_count;
            }
        }
        Ok(affected)
    }
}
