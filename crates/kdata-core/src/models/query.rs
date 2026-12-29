// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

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
