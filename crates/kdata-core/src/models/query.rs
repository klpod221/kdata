// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::connection::EngineKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CellValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Json(String),
    Bytes(Vec<u8>),
}

impl CellValue {
    /// Returns `None` for SQL `NULL`, or a formatted string representation.
    pub fn to_display_string(&self) -> Option<String> {
        match self {
            Self::Null => None,
            Self::Bool(b) => Some(if *b { "true" } else { "false" }.to_string()),
            Self::Int(n) => Some(n.to_string()),
            Self::Float(f) => Some(f.to_string()),
            Self::Text(s) | Self::Json(s) => Some(s.clone()),
            Self::Bytes(bytes) => Some(format!("<{} bytes>", bytes.len())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnMeta {
    pub name: String,
    pub type_name: String,
    pub is_numeric: bool,
}

impl ColumnMeta {
    pub fn new(name: impl Into<String>, type_name: impl Into<String>) -> Self {
        let type_name = type_name.into();
        let lower = type_name.to_ascii_lowercase();
        let is_numeric = lower.contains("int")
            || lower.contains("num")
            || lower.contains("dec")
            || lower.contains("real")
            || lower.contains("float")
            || lower.contains("double")
            || lower.contains("serial");
        Self {
            name: name.into(),
            type_name,
            is_numeric,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct QueryResult {
    pub columns: Vec<ColumnMeta>,
    pub rows: Vec<Vec<CellValue>>,
    pub elapsed_ms: u64,
    pub affected_rows: Option<u64>,
    pub total_rows: Option<usize>,
    pub messages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableTarget {
    pub database: String,
    pub schema: String,
    pub table: String,
}

impl TableTarget {
    pub fn display_name(&self) -> String {
        if self.schema.is_empty() || self.schema == "main" {
            self.table.clone()
        } else {
            format!("{}.{}", self.schema, self.table)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForeignKeyInfo {
    pub from_col: String,
    pub ref_schema: String,
    pub ref_table: String,
    pub ref_col: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TableMetadata {
    pub primary_keys: Vec<String>,
    pub foreign_keys: Vec<ForeignKeyInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RowMutation {
    Update {
        pk_values: Vec<(String, CellValue)>,
        changes: Vec<(String, CellValue)>,
    },
    Insert {
        values: Vec<(String, CellValue)>,
    },
    Delete {
        pk_values: Vec<(String, CellValue)>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TablePageQuery {
    pub filter: String,
    pub sort_col: Option<String>,
    pub sort_asc: bool,
    pub page: usize,
    pub page_size: usize,
}

impl Default for TablePageQuery {
    fn default() -> Self {
        Self {
            filter: String::new(),
            sort_col: None,
            sort_asc: true,
            page: 1,
            page_size: 100,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerInfo {
    pub version: String,
    pub latency_ms: u64,
}

pub fn quote_ident_for(engine: EngineKind, ident: &str) -> String {
    match engine {
        EngineKind::Mysql => format!("`{}`", ident.replace('`', "``")),
        EngineKind::Mssql => format!("[{}]", ident.replace(']', "]]")),
        _ => format!("\"{}\"", ident.replace('"', "\"\"")),
    }
}

pub fn qualify_table_for(engine: EngineKind, target: &TableTarget) -> String {
    let t = quote_ident_for(engine, &target.table);
    if target.schema.is_empty() || target.schema == "main" {
        t
    } else {
        format!("{}.{t}", quote_ident_for(engine, &target.schema))
    }
}

pub fn sql_literal(cell: &CellValue) -> String {
    match cell {
        CellValue::Null => "NULL".to_string(),
        CellValue::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        CellValue::Int(n) => n.to_string(),
        CellValue::Float(f) => f.to_string(),
        CellValue::Text(s) | CellValue::Json(s) => {
            format!("'{}'", s.replace('\'', "''"))
        }
        CellValue::Bytes(bytes) => {
            let mut hex = String::with_capacity(bytes.len() * 2 + 3);
            hex.push_str("X'");
            for b in bytes {
                use std::fmt::Write;
                let _ = write!(&mut hex, "{b:02x}");
            }
            hex.push('\'');
            hex
        }
    }
}

pub fn generate_mutation_sql(
    engine: EngineKind,
    target: &TableTarget,
    mutations: &[RowMutation],
) -> Vec<String> {
    let qtable = qualify_table_for(engine, target);
    let mut out = Vec::with_capacity(mutations.len());

    for m in mutations {
        match m {
            RowMutation::Update { pk_values, changes } => {
                if pk_values.is_empty() || changes.is_empty() {
                    continue;
                }
                let set_clause = changes
                    .iter()
                    .map(|(col, val)| {
                        format!("{} = {}", quote_ident_for(engine, col), sql_literal(val))
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let where_clause = pk_values
                    .iter()
                    .map(|(col, val)| {
                        if matches!(val, CellValue::Null) {
                            format!("{} IS NULL", quote_ident_for(engine, col))
                        } else {
                            format!("{} = {}", quote_ident_for(engine, col), sql_literal(val))
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" AND ");
                out.push(format!("UPDATE {qtable} SET {set_clause} WHERE {where_clause};"));
            }
            RowMutation::Insert { values } => {
                if values.is_empty() {
                    continue;
                }
                let cols = values
                    .iter()
                    .map(|(col, _)| quote_ident_for(engine, col))
                    .collect::<Vec<_>>()
                    .join(", ");
                let vals = values
                    .iter()
                    .map(|(_, val)| sql_literal(val))
                    .collect::<Vec<_>>()
                    .join(", ");
                out.push(format!("INSERT INTO {qtable} ({cols}) VALUES ({vals});"));
            }
            RowMutation::Delete { pk_values } => {
                if pk_values.is_empty() {
                    continue;
                }
                let where_clause = pk_values
                    .iter()
                    .map(|(col, val)| {
                        if matches!(val, CellValue::Null) {
                            format!("{} IS NULL", quote_ident_for(engine, col))
                        } else {
                            format!("{} = {}", quote_ident_for(engine, col), sql_literal(val))
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" AND ");
                out.push(format!("DELETE FROM {qtable} WHERE {where_clause};"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_dialect_quoted_mutation_sql() {
        let target = TableTarget {
            database: "app".into(),
            schema: "public".into(),
            table: "users".into(),
        };
        let muts = vec![
            RowMutation::Update {
                pk_values: vec![("id".into(), CellValue::Int(42))],
                changes: vec![("name".into(), CellValue::Text("O'Reilly".into()))],
            },
            RowMutation::Insert {
                values: vec![("name".into(), CellValue::Text("Alice".into()))],
            },
            RowMutation::Delete {
                pk_values: vec![("id".into(), CellValue::Int(7))],
            },
        ];

        let pg = generate_mutation_sql(EngineKind::Postgres, &target, &muts);
        assert_eq!(
            pg[0],
            "UPDATE \"public\".\"users\" SET \"name\" = 'O''Reilly' WHERE \"id\" = 42;"
        );
        assert_eq!(pg[1], "INSERT INTO \"public\".\"users\" (\"name\") VALUES ('Alice');");
        assert_eq!(pg[2], "DELETE FROM \"public\".\"users\" WHERE \"id\" = 7;");

        let my = generate_mutation_sql(EngineKind::Mysql, &target, &muts);
        assert!(my[0].starts_with("UPDATE `public`.`users` SET `name` = 'O''Reilly'"));

        let ms = generate_mutation_sql(EngineKind::Mssql, &target, &muts);
        assert!(ms[0].starts_with("UPDATE [public].[users] SET [name] = 'O''Reilly'"));
    }
}
