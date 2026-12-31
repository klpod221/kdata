// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;

use crate::error::{KDataError, Result};
use crate::models::{
    CellValue, EngineKind, QueryResult, RowMutation, quote_ident_for, sql_literal,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Csv,
    Json,
    Ndjson,
    SqlInsert,
    Markdown,
}

impl ExportFormat {
    pub fn from_path(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("json") => Self::Json,
            Some("ndjson") | Some("jsonl") => Self::Ndjson,
            Some("sql") => Self::SqlInsert,
            Some("md") | Some("markdown") => Self::Markdown,
            _ => Self::Csv,
        }
    }
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn cell_to_json(cell: &CellValue) -> serde_json::Value {
    match cell {
        CellValue::Null => serde_json::Value::Null,
        CellValue::Bool(b) => serde_json::Value::Bool(*b),
        CellValue::Int(i) => serde_json::json!(i),
        CellValue::Float(f) => serde_json::json!(f),
        CellValue::Text(s) => serde_json::Value::String(s.clone()),
        CellValue::Json(s) => {
            serde_json::from_str(s).unwrap_or_else(|_| serde_json::Value::String(s.clone()))
        }
        CellValue::Bytes(bytes) => serde_json::Value::String(format!("<{} bytes>", bytes.len())),
    }
}

pub fn export_query_result(
    path: &Path,
    format: ExportFormat,
    table_name: &str,
    engine: EngineKind,
    result: &QueryResult,
) -> Result<usize> {
    let file = File::create(path)?;
    let mut w = BufWriter::new(file);

    match format {
        ExportFormat::Csv => {
            let header = result
                .columns
                .iter()
                .map(|c| csv_escape(&c.name))
                .collect::<Vec<_>>()
                .join(",");
            writeln!(w, "{header}")?;
            for row in &result.rows {
                let line = row
                    .iter()
                    .map(|c| csv_escape(c.to_display_string().as_deref().unwrap_or("")))
                    .collect::<Vec<_>>()
                    .join(",");
                writeln!(w, "{line}")?;
            }
        }
        ExportFormat::Json => {
            let items: Vec<serde_json::Value> = result
                .rows
                .iter()
                .map(|row| {
                    let mut map = serde_json::Map::new();
                    for (idx, col) in result.columns.iter().enumerate() {
                        let val = row
                            .get(idx)
                            .map(cell_to_json)
                            .unwrap_or(serde_json::Value::Null);
                        map.insert(col.name.clone(), val);
                    }
                    serde_json::Value::Object(map)
                })
                .collect();
            let text = serde_json::to_string_pretty(&items)
                .map_err(|e| KDataError::InvalidInput(e.to_string()))?;
            w.write_all(text.as_bytes())?;
        }
        ExportFormat::Ndjson => {
            for row in &result.rows {
                let mut map = serde_json::Map::new();
                for (idx, col) in result.columns.iter().enumerate() {
                    let val = row
                        .get(idx)
                        .map(cell_to_json)
                        .unwrap_or(serde_json::Value::Null);
                    map.insert(col.name.clone(), val);
                }
                let line = serde_json::to_string(&serde_json::Value::Object(map))
                    .map_err(|e| KDataError::InvalidInput(e.to_string()))?;
                writeln!(w, "{line}")?;
            }
        }
        ExportFormat::SqlInsert => {
            let qtable = quote_ident_for(engine, if table_name.is_empty() { "table" } else { table_name });
            let cols = result
                .columns
                .iter()
                .map(|c| quote_ident_for(engine, &c.name))
                .collect::<Vec<_>>()
                .join(", ");
            for row in &result.rows {
                let vals = row.iter().map(sql_literal).collect::<Vec<_>>().join(", ");
                writeln!(w, "INSERT INTO {qtable} ({cols}) VALUES ({vals});")?;
            }
        }
        ExportFormat::Markdown => {
            let header = result
                .columns
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>()
                .join(" | ");
            let sep = result
                .columns
                .iter()
                .map(|_| "---")
                .collect::<Vec<_>>()
                .join(" | ");
            writeln!(w, "| {header} |")?;
            writeln!(w, "| {sep} |")?;
            for row in &result.rows {
                let line = row
                    .iter()
                    .map(|c| {
                        c.to_display_string()
                            .unwrap_or_else(|| "NULL".to_string())
                            .replace('|', "\\|")
                    })
                    .collect::<Vec<_>>()
                    .join(" | ");
                writeln!(w, "| {line} |")?;
            }
        }
    }

    w.flush()?;
    Ok(result.rows.len())
}

fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    let mut in_quotes = false;

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cur.push(chars.next().unwrap());
                } else {
                    in_quotes = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            in_quotes = true;
        } else if c == ',' {
            fields.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    fields.push(cur);
    fields
}

pub fn import_csv_to_mutations(path: &Path) -> Result<Vec<RowMutation>> {
    let content = fs::read_to_string(path)?;
    let mut lines = content.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return Ok(Vec::new());
    };
    let headers = parse_csv_line(header_line);
    let mut mutations = Vec::new();
    for line in lines {
        let fields = parse_csv_line(line);
        let values = headers
            .iter()
            .enumerate()
            .map(|(idx, col)| {
                let raw = fields.get(idx).cloned().unwrap_or_default();
                let val = if raw.is_empty() {
                    CellValue::Null
                } else {
                    CellValue::Text(raw)
                };
                (col.clone(), val)
            })
            .collect();
        mutations.push(RowMutation::Insert { values });
    }
    Ok(mutations)
}

pub fn import_json_to_mutations(path: &Path) -> Result<Vec<RowMutation>> {
    let content = fs::read_to_string(path)?;
    let parsed: serde_json::Value = serde_json::from_str(&content)
        .map_err(|e| KDataError::InvalidInput(format!("Invalid JSON import file: {e}")))?;
    let Some(arr) = parsed.as_array() else {
        return Err(KDataError::InvalidInput(
            "JSON import file must contain an array of objects".into(),
        ));
    };
    let mut mutations = Vec::new();
    for item in arr {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let values = obj
            .iter()
            .map(|(k, v)| {
                let cell = match v {
                    serde_json::Value::Null => CellValue::Null,
                    serde_json::Value::Bool(b) => CellValue::Bool(*b),
                    serde_json::Value::Number(n) => {
                        if let Some(i) = n.as_i64() {
                            CellValue::Int(i)
                        } else {
                            CellValue::Float(n.as_f64().unwrap_or(0.0))
                        }
                    }
                    serde_json::Value::String(s) => CellValue::Text(s.clone()),
                    other => CellValue::Json(other.to_string()),
                };
                (k.clone(), cell)
            })
            .collect();
        mutations.push(RowMutation::Insert { values });
    }
    Ok(mutations)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ColumnMeta;

    #[test]
    fn exports_and_imports_csv_json_sql_markdown() {
        let dir = tempfile::tempdir().unwrap();
        let res = QueryResult {
            columns: vec![ColumnMeta::new("id", "int"), ColumnMeta::new("name", "text")],
            rows: vec![
                vec![CellValue::Int(1), CellValue::Text("Alice".into())],
                vec![CellValue::Int(2), CellValue::Text("Bob, Jr.".into())],
            ],
            ..QueryResult::default()
        };

        let csv_path = dir.path().join("out.csv");
        export_query_result(&csv_path, ExportFormat::Csv, "users", EngineKind::Postgres, &res)
            .unwrap();
        let imported = import_csv_to_mutations(&csv_path).unwrap();
        assert_eq!(imported.len(), 2);

        let json_path = dir.path().join("out.json");
        export_query_result(&json_path, ExportFormat::Json, "users", EngineKind::Postgres, &res)
            .unwrap();
        let imported_json = import_json_to_mutations(&json_path).unwrap();
        assert_eq!(imported_json.len(), 2);

        let sql_path = dir.path().join("out.sql");
        export_query_result(&sql_path, ExportFormat::SqlInsert, "users", EngineKind::Postgres, &res)
            .unwrap();
        let sql_text = fs::read_to_string(sql_path).unwrap();
        assert!(sql_text.contains("INSERT INTO \"users\""));

        let md_path = dir.path().join("out.md");
        export_query_result(&md_path, ExportFormat::Markdown, "users", EngineKind::Postgres, &res)
            .unwrap();
        let md_text = fs::read_to_string(md_path).unwrap();
        assert!(md_text.contains("| id | name |"));
    }
}
