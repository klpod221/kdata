// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{HashMap, HashSet};

use crate::models::{EngineKind, SchemaNode, SchemaNodeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestionKind {
    Keyword,
    Table,
    View,
    Column,
    Function,
    Schema,
    Command,
    Operator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub label: String,
    pub insert_text: String,
    pub kind: SuggestionKind,
    pub detail: Option<String>,
    pub sort_priority: u8,
}

impl Suggestion {
    fn new(
        label: impl Into<String>,
        kind: SuggestionKind,
        detail: Option<String>,
        sort_priority: u8,
    ) -> Self {
        let label = label.into();
        Self {
            insert_text: label.clone(),
            label,
            kind,
            detail,
            sort_priority,
        }
    }
}

#[derive(Debug, Clone)]
struct TableInfo {
    schema: String,
    name: String,
    kind: SchemaNodeKind,
    columns: Vec<(String, String)>,
}

const SQL_COMMON_KEYWORDS: &[&str] = &[
    "SELECT",
    "FROM",
    "WHERE",
    "JOIN",
    "INNER JOIN",
    "LEFT JOIN",
    "RIGHT JOIN",
    "FULL JOIN",
    "CROSS JOIN",
    "ON",
    "AS",
    "AND",
    "OR",
    "NOT",
    "IN",
    "IS NULL",
    "IS NOT NULL",
    "LIKE",
    "BETWEEN",
    "CASE WHEN",
    "THEN",
    "ELSE",
    "END",
    "GROUP BY",
    "HAVING",
    "ORDER BY",
    "ASC",
    "DESC",
    "LIMIT",
    "OFFSET",
    "DISTINCT",
    "UNION",
    "UNION ALL",
    "WITH",
    "INSERT INTO",
    "VALUES",
    "UPDATE",
    "SET",
    "DELETE FROM",
    "CREATE TABLE",
    "ALTER TABLE",
    "DROP TABLE",
    "CREATE INDEX",
    "EXPLAIN",
];

const SQL_CLAUSE_KEYWORDS: &[&str] = &[
    "AND",
    "OR",
    "NOT",
    "AS",
    "IN",
    "IS NULL",
    "IS NOT NULL",
    "LIKE",
    "BETWEEN",
    "EXISTS",
    "CASE WHEN",
    "THEN",
    "ELSE",
    "END",
    "ASC",
    "DESC",
    "DISTINCT",
    "TRUE",
    "FALSE",
    "NULL",
];

const SQL_FUNCTIONS_COMMON: &[(&str, &str)] = &[
    ("COUNT(*)", "aggregate"),
    ("SUM()", "aggregate"),
    ("AVG()", "aggregate"),
    ("MIN()", "aggregate"),
    ("MAX()", "aggregate"),
    ("COALESCE()", "null handling"),
    ("NULLIF()", "null handling"),
    ("LOWER()", "string"),
    ("UPPER()", "string"),
    ("LENGTH()", "string"),
    ("TRIM()", "string"),
    ("SUBSTRING()", "string"),
    ("REPLACE()", "string"),
    ("CONCAT()", "string"),
    ("CAST()", "conversion"),
    ("ROUND()", "math"),
    ("ABS()", "math"),
];

const PG_EXTRA_KEYWORDS: &[&str] = &[
    "ILIKE",
    "RETURNING",
    "ON CONFLICT",
    "DO NOTHING",
    "EXPLAIN ANALYZE",
    "LATERAL",
];

const PG_EXTRA_FUNCTIONS: &[(&str, &str)] = &[
    ("NOW()", "timestamp"),
    ("DATE_TRUNC()", "timestamp"),
    ("TO_CHAR()", "formatting"),
    ("JSONB_BUILD_OBJECT()", "jsonb"),
    ("JSONB_AGG()", "jsonb aggregate"),
    ("ARRAY_AGG()", "aggregate"),
    ("STRING_AGG()", "aggregate"),
    ("GEN_RANDOM_UUID()", "uuid"),
];

const MYSQL_EXTRA_KEYWORDS: &[&str] = &[
    "ON DUPLICATE KEY UPDATE",
    "SHOW TABLES",
    "SHOW DATABASES",
    "DESCRIBE",
    "REPLACE INTO",
];

const MYSQL_EXTRA_FUNCTIONS: &[(&str, &str)] = &[
    ("NOW()", "datetime"),
    ("IFNULL()", "null handling"),
    ("DATE_FORMAT()", "datetime"),
    ("GROUP_CONCAT()", "aggregate"),
    ("JSON_EXTRACT()", "json"),
    ("UUID()", "uuid"),
];

const SQLITE_EXTRA_KEYWORDS: &[&str] = &["PRAGMA", "EXPLAIN QUERY PLAN", "ON CONFLICT"];

const SQLITE_EXTRA_FUNCTIONS: &[(&str, &str)] = &[
    ("IFNULL()", "null handling"),
    ("STRFTIME()", "datetime"),
    ("GROUP_CONCAT()", "aggregate"),
    ("JSON_EXTRACT()", "json"),
    ("PRINTF()", "formatting"),
];

const MSSQL_EXTRA_KEYWORDS: &[&str] = &["TOP", "NOLOCK", "OUTPUT", "MERGE", "EXEC"];

const MSSQL_EXTRA_FUNCTIONS: &[(&str, &str)] = &[
    ("GETDATE()", "datetime"),
    ("ISNULL()", "null handling"),
    ("DATEADD()", "datetime"),
    ("DATEDIFF()", "datetime"),
    ("NEWID()", "uuid"),
    ("STRING_AGG()", "aggregate"),
];

const REDIS_COMMANDS: &[(&str, &str)] = &[
    ("GET", "key"),
    ("SET", "key value [EX seconds]"),
    ("DEL", "key [key ...]"),
    ("EXISTS", "key [key ...]"),
    ("EXPIRE", "key seconds"),
    ("TTL", "key"),
    ("HGET", "key field"),
    ("HSET", "key field value"),
    ("HGETALL", "key"),
    ("HDEL", "key field [field ...]"),
    ("LPUSH", "key element [element ...]"),
    ("RPUSH", "key element [element ...]"),
    ("LRANGE", "key start stop"),
    ("LPOP", "key [count]"),
    ("SADD", "key member [member ...]"),
    ("SMEMBERS", "key"),
    ("ZADD", "key score member"),
    ("ZRANGE", "key start stop [WITHSCORES]"),
    ("SCAN", "cursor [MATCH pattern] [COUNT count]"),
    ("KEYS", "pattern"),
    ("INFO", "[section]"),
    ("DBSIZE", "number of keys"),
    ("TYPE", "key"),
    ("MEMORY USAGE", "key"),
    ("PING", "[message]"),
];

const MONGO_OPERATORS: &[(&str, &str)] = &[
    ("$match", "stage"),
    ("$group", "stage"),
    ("$project", "stage"),
    ("$sort", "stage"),
    ("$limit", "stage"),
    ("$skip", "stage"),
    ("$lookup", "stage"),
    ("$unwind", "stage"),
    ("$eq", "comparison"),
    ("$ne", "comparison"),
    ("$gt", "comparison"),
    ("$gte", "comparison"),
    ("$lt", "comparison"),
    ("$lte", "comparison"),
    ("$in", "comparison"),
    ("$nin", "comparison"),
    ("$and", "logical"),
    ("$or", "logical"),
    ("$regex", "evaluation"),
    ("$exists", "element"),
    ("$set", "update"),
    ("$unset", "update"),
    ("$inc", "update"),
    ("$push", "array update"),
];

/// Generate schema-aware completion suggestions for the given query text and cursor offset.
pub fn complete_query(
    text: &str,
    cursor_byte: usize,
    engine: EngineKind,
    schema_tree: &[SchemaNode],
) -> Vec<Suggestion> {
    let clamped = clamp_char_boundary(text, cursor_byte);
    match engine {
        EngineKind::Redis => complete_redis(text, clamped, schema_tree),
        EngineKind::Mongo => complete_mongo(schema_tree),
        EngineKind::Sqlite | EngineKind::Postgres | EngineKind::Mysql | EngineKind::Mssql => {
            complete_sql(text, clamped, engine, schema_tree)
        }
    }
}

fn clamp_char_boundary(text: &str, byte_idx: usize) -> usize {
    let mut idx = byte_idx.min(text.len());
    while idx > 0 && !text.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn complete_redis(text: &str, cursor_byte: usize, schema_tree: &[SchemaNode]) -> Vec<Suggestion> {
    let before = &text[..cursor_byte];
    let current_line = before.rsplit('\n').next().unwrap_or(before);
    let trimmed = current_line.trim_start();
    let has_space = trimmed.contains(char::is_whitespace);

    let mut out = Vec::new();
    if !has_space {
        for &(cmd, usage) in REDIS_COMMANDS {
            out.push(Suggestion::new(
                cmd,
                SuggestionKind::Command,
                Some(usage.to_string()),
                1,
            ));
        }
    } else {
        let mut keys = Vec::new();
        collect_redis_keys(schema_tree, &mut keys);
        let mut seen = HashSet::new();
        for key in keys {
            if seen.insert(key.clone()) {
                out.push(Suggestion::new(
                    key,
                    SuggestionKind::Table,
                    Some("key".to_string()),
                    1,
                ));
            }
        }
    }
    out
}

fn collect_redis_keys(nodes: &[SchemaNode], out: &mut Vec<String>) {
    for node in nodes {
        if node.children.is_empty() && matches!(node.kind, SchemaNodeKind::Table | SchemaNodeKind::Column) {
            out.push(if node.id.is_empty() {
                node.label.clone()
            } else {
                node.id.clone()
            });
        } else {
            if matches!(node.kind, SchemaNodeKind::Table) {
                out.push(node.label.clone());
            }
            collect_redis_keys(&node.children, out);
        }
    }
}

fn complete_mongo(schema_tree: &[SchemaNode]) -> Vec<Suggestion> {
    let mut out = Vec::new();
    let (_, tables) = flatten_schema(schema_tree);
    for table in tables {
        out.push(Suggestion::new(
            table.name,
            SuggestionKind::Table,
            Some("collection".to_string()),
            1,
        ));
    }
    for &(op, detail) in MONGO_OPERATORS {
        out.push(Suggestion::new(
            op,
            SuggestionKind::Operator,
            Some(detail.to_string()),
            2,
        ));
    }
    out
}

fn flatten_schema(nodes: &[SchemaNode]) -> (Vec<String>, Vec<TableInfo>) {
    let mut schemas = Vec::new();
    let mut tables = Vec::new();
    let mut seen_schemas = HashSet::new();

    fn walk(
        nodes: &[SchemaNode],
        current_schema: &str,
        schemas: &mut Vec<String>,
        seen_schemas: &mut HashSet<String>,
        tables: &mut Vec<TableInfo>,
    ) {
        for node in nodes {
            match node.kind {
                SchemaNodeKind::Schema => {
                    let s = if node.label.is_empty() {
                        current_schema.to_string()
                    } else {
                        node.label.clone()
                    };
                    if !s.is_empty() && seen_schemas.insert(s.clone()) {
                        schemas.push(s.clone());
                    }
                    walk(&node.children, &s, schemas, seen_schemas, tables);
                }
                SchemaNodeKind::Database => {
                    walk(&node.children, current_schema, schemas, seen_schemas, tables);
                }
                SchemaNodeKind::Table | SchemaNodeKind::View => {
                    let schema = if !node.schema.is_empty() {
                        node.schema.clone()
                    } else {
                        current_schema.to_string()
                    };
                    if !schema.is_empty() && seen_schemas.insert(schema.clone()) {
                        schemas.push(schema.clone());
                    }
                    let mut columns = Vec::new();
                    for child in &node.children {
                        if child.kind == SchemaNodeKind::Column {
                            columns.push((child.label.clone(), child.detail.clone()));
                        }
                    }
                    tables.push(TableInfo {
                        schema,
                        name: node.label.clone(),
                        kind: node.kind,
                        columns,
                    });
                }
                SchemaNodeKind::Column | SchemaNodeKind::Index | SchemaNodeKind::ForeignKey => {}
            }
        }
    }

    walk(nodes, "", &mut schemas, &mut seen_schemas, &mut tables);
    (schemas, tables)
}

/// Isolate the `;`-delimited SQL statement containing `cursor_byte`, returning
/// `(statement_text, cursor_byte_within_statement)`.
fn isolate_statement(text: &str, cursor_byte: usize) -> (&str, usize) {
    let bytes = text.as_bytes();
    let mut stmt_start = 0usize;
    let mut stmt_end = text.len();
    let mut i = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    let mut in_line_comment = false;
    let mut in_block_comment = false;

    while i < bytes.len() {
        let b = bytes[i];
        if in_line_comment {
            if b == b'\n' {
                in_line_comment = false;
            }
            i += 1;
            continue;
        }
        if in_block_comment {
            if b == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                in_block_comment = false;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        if in_single {
            if b == b'\'' {
                if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                    i += 2;
                    continue;
                }
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            if b == b'"' {
                in_double = false;
            }
            i += 1;
            continue;
        }

        if b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            in_line_comment = true;
            i += 2;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            in_block_comment = true;
            i += 2;
            continue;
        }
        if b == b'\'' {
            in_single = true;
            i += 1;
            continue;
        }
        if b == b'"' {
            in_double = true;
            i += 1;
            continue;
        }
        if b == b';' {
            if i < cursor_byte {
                stmt_start = i + 1;
            } else {
                stmt_end = i;
                break;
            }
        }
        i += 1;
    }

    let s = clamp_char_boundary(text, stmt_start);
    let e = clamp_char_boundary(text, stmt_end.max(s));
    let rel = cursor_byte.saturating_sub(s).min(e - s);
    (&text[s..e], rel)
}

fn strip_quotes(ident: &str) -> &str {
    ident.trim_matches(|c| c == '"' || c == '`' || c == '[' || c == ']')
}

fn tokenize_sql_words(sql: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut chars = sql.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
            // Skip single-quoted string literal.
            while let Some(sc) = chars.next() {
                if sc == '\'' {
                    if chars.peek() == Some(&'\'') {
                        chars.next();
                    } else {
                        break;
                    }
                }
            }
            continue;
        }
        if c.is_alphanumeric() || c == '_' || c == '.' || c == '"' || c == '`' {
            cur.push(c);
        } else {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
            if matches!(c, ',' | '(' | ')' | ';') {
                words.push(c.to_string());
            }
        }
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    words
}

fn is_alias_stopword(word: &str) -> bool {
    matches!(
        word.to_ascii_uppercase().as_str(),
        "WHERE"
            | "JOIN"
            | "INNER"
            | "LEFT"
            | "RIGHT"
            | "FULL"
            | "CROSS"
            | "ON"
            | "GROUP"
            | "ORDER"
            | "HAVING"
            | "LIMIT"
            | "OFFSET"
            | "SET"
            | "VALUES"
            | "UNION"
            | "INTERSECT"
            | "EXCEPT"
            | "RETURNING"
            | "USING"
            | "WINDOW"
            | "SELECT"
            | "FROM"
            | "AS"
            | "AND"
            | "OR"
    )
}

/// Extract referenced tables and optional aliases from `FROM` / `JOIN` clauses.
fn extract_table_aliases(stmt: &str) -> (Vec<String>, HashMap<String, String>) {
    let words = tokenize_sql_words(stmt);
    let mut tables = Vec::new();
    let mut aliases = HashMap::new();
    let mut i = 0usize;

    while i < words.len() {
        let upper = words[i].to_ascii_uppercase();
        if (upper == "FROM" || upper == "JOIN") && i + 1 < words.len() {
            let raw_tbl = strip_quotes(&words[i + 1]);
            if raw_tbl != "(" && !raw_tbl.is_empty() && !is_alias_stopword(raw_tbl) {
                let tbl_name = raw_tbl.rsplit('.').next().unwrap_or(raw_tbl).to_string();
                let tbl_lower = tbl_name.to_ascii_lowercase();
                if !tables.contains(&tbl_lower) {
                    tables.push(tbl_lower.clone());
                }
                let mut next = i + 2;
                if next < words.len() && words[next].eq_ignore_ascii_case("AS") {
                    next += 1;
                }
                if next < words.len() {
                    let cand = strip_quotes(&words[next]);
                    if !cand.is_empty()
                        && cand != ","
                        && cand != "("
                        && cand != ")"
                        && !is_alias_stopword(cand)
                    {
                        aliases.insert(cand.to_ascii_lowercase(), tbl_lower);
                        i = next + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }

    (tables, aliases)
}

fn dot_qualifier_before_cursor(before: &str) -> Option<String> {
    let trimmed = before.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_' || c == '$');
    let without_dot = trimmed.strip_suffix('.')?;
    let qual = without_dot
        .rsplit(|c: char| !c.is_alphanumeric() && c != '_' && c != '"' && c != '`')
        .next()
        .unwrap_or("");
    let clean = strip_quotes(qual);
    if clean.is_empty() {
        None
    } else {
        Some(clean.to_ascii_lowercase())
    }
}

fn last_clause_keyword(before: &str) -> Option<String> {
    let words = tokenize_sql_words(before);
    // Drop the partial identifier currently being typed at the end of `before`.
    let ends_with_word = before
        .chars()
        .last()
        .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$');
    let slice_len = if ends_with_word && !words.is_empty() {
        words.len() - 1
    } else {
        words.len()
    };
    for w in words[..slice_len].iter().rev() {
        let up = w.to_ascii_uppercase();
        if matches!(
            up.as_str(),
            "FROM"
                | "JOIN"
                | "INTO"
                | "UPDATE"
                | "TABLE"
                | "TRUNCATE"
                | "SELECT"
                | "WHERE"
                | "ON"
                | "AND"
                | "OR"
                | "SET"
                | "HAVING"
                | "GROUP"
                | "ORDER"
                | "BY"
        ) {
            return Some(up);
        }
    }
    None
}

fn dialect_keywords(engine: EngineKind) -> Vec<&'static str> {
    let mut kws: Vec<&'static str> = SQL_COMMON_KEYWORDS.to_vec();
    match engine {
        EngineKind::Postgres => kws.extend_from_slice(PG_EXTRA_KEYWORDS),
        EngineKind::Mysql => kws.extend_from_slice(MYSQL_EXTRA_KEYWORDS),
        EngineKind::Sqlite => kws.extend_from_slice(SQLITE_EXTRA_KEYWORDS),
        EngineKind::Mssql => kws.extend_from_slice(MSSQL_EXTRA_KEYWORDS),
        EngineKind::Redis | EngineKind::Mongo => {}
    }
    kws
}

fn dialect_functions(engine: EngineKind) -> Vec<(&'static str, &'static str)> {
    let mut fns: Vec<(&'static str, &'static str)> = SQL_FUNCTIONS_COMMON.to_vec();
    match engine {
        EngineKind::Postgres => fns.extend_from_slice(PG_EXTRA_FUNCTIONS),
        EngineKind::Mysql => fns.extend_from_slice(MYSQL_EXTRA_FUNCTIONS),
        EngineKind::Sqlite => fns.extend_from_slice(SQLITE_EXTRA_FUNCTIONS),
        EngineKind::Mssql => fns.extend_from_slice(MSSQL_EXTRA_FUNCTIONS),
        EngineKind::Redis | EngineKind::Mongo => {}
    }
    fns
}

fn complete_sql(
    text: &str,
    cursor_byte: usize,
    engine: EngineKind,
    schema_tree: &[SchemaNode],
) -> Vec<Suggestion> {
    let (stmt, rel_cursor) = isolate_statement(text, cursor_byte);
    let before = &stmt[..rel_cursor];
    let (schemas, tables) = flatten_schema(schema_tree);
    let (ref_tables, aliases) = extract_table_aliases(stmt);

    let mut out = Vec::new();
    let mut seen = HashSet::new();

    // 1. Dot-qualified completion (`alias.` / `table.` / `schema.`).
    if let Some(qual) = dot_qualifier_before_cursor(before) {
        let mut matched_any = false;
        // Check table alias or exact table name first.
        let target_table = aliases.get(&qual).cloned().unwrap_or_else(|| qual.clone());
        for table in &tables {
            if table.name.eq_ignore_ascii_case(&target_table) {
                matched_any = true;
                for (col, detail) in &table.columns {
                    let key = format!("col:{col}");
                    if seen.insert(key) {
                        let d = if detail.is_empty() {
                            Some(table.name.clone())
                        } else {
                            Some(format!("{} · {detail}", table.name))
                        };
                        out.push(Suggestion::new(col, SuggestionKind::Column, d, 0));
                    }
                }
            }
        }
        // Also check schema name (e.g. `public.`).
        for table in &tables {
            if table.schema.eq_ignore_ascii_case(&qual) {
                matched_any = true;
                let kind = if table.kind == SchemaNodeKind::View {
                    SuggestionKind::View
                } else {
                    SuggestionKind::Table
                };
                let key = format!("tbl:{}.{}", table.schema, table.name);
                if seen.insert(key) {
                    out.push(Suggestion::new(
                        &table.name,
                        kind,
                        Some(table.schema.clone()),
                        0,
                    ));
                }
            }
        }
        if matched_any {
            return out;
        }
    }

    // 2. Clause-aware completion.
    match last_clause_keyword(before).as_deref() {
        Some("FROM" | "JOIN" | "INTO" | "UPDATE" | "TABLE" | "TRUNCATE") => {
            for schema in &schemas {
                let key = format!("sch:{schema}");
                if seen.insert(key) {
                    out.push(Suggestion::new(
                        schema,
                        SuggestionKind::Schema,
                        Some("schema".to_string()),
                        2,
                    ));
                }
            }
            for table in &tables {
                let kind = if table.kind == SchemaNodeKind::View {
                    SuggestionKind::View
                } else {
                    SuggestionKind::Table
                };
                let detail = if table.schema.is_empty() {
                    None
                } else {
                    Some(table.schema.clone())
                };
                let key = format!("tbl:{}.{}", table.schema, table.name);
                if seen.insert(key) {
                    out.push(Suggestion::new(&table.name, kind, detail, 1));
                }
            }
        }
        Some("SELECT" | "WHERE" | "ON" | "AND" | "OR" | "SET" | "HAVING" | "BY") => {
            // Prioritize columns from tables referenced in FROM/JOIN of this statement.
            for table in &tables {
                if ref_tables.iter().any(|t| table.name.eq_ignore_ascii_case(t)) {
                    for (col, detail) in &table.columns {
                        let key = format!("col:{col}");
                        if seen.insert(key) {
                            let d = if detail.is_empty() {
                                Some(table.name.clone())
                            } else {
                                Some(format!("{} · {detail}", table.name))
                            };
                            out.push(Suggestion::new(col, SuggestionKind::Column, d, 0));
                        }
                    }
                }
            }
            // Also include aliases and referenced tables for quick `alias.` completion.
            for (alias, tbl) in &aliases {
                let key = format!("al:{alias}");
                if seen.insert(key) {
                    out.push(Suggestion::new(
                        alias,
                        SuggestionKind::Table,
                        Some(format!("alias → {tbl}")),
                        1,
                    ));
                }
            }
            // If no table was referenced yet (e.g. typing `SELECT ` before `FROM`), include all columns.
            if ref_tables.is_empty() {
                for table in &tables {
                    for (col, detail) in &table.columns {
                        let key = format!("col:{col}");
                        if seen.insert(key) {
                            let d = if detail.is_empty() {
                                Some(table.name.clone())
                            } else {
                                Some(format!("{} · {detail}", table.name))
                            };
                            out.push(Suggestion::new(col, SuggestionKind::Column, d, 2));
                        }
                    }
                }
            }
            for (fn_name, cat) in dialect_functions(engine) {
                if seen.insert(format!("fn:{fn_name}")) {
                    out.push(Suggestion::new(
                        fn_name,
                        SuggestionKind::Function,
                        Some(cat.to_string()),
                        3,
                    ));
                }
            }
            for kw in SQL_CLAUSE_KEYWORDS {
                if seen.insert(format!("kw:{kw}")) {
                    out.push(Suggestion::new(*kw, SuggestionKind::Keyword, None, 4));
                }
            }
        }
        _ => {
            for kw in dialect_keywords(engine) {
                if seen.insert(format!("kw:{kw}")) {
                    out.push(Suggestion::new(kw, SuggestionKind::Keyword, None, 1));
                }
            }
            for table in &tables {
                let kind = if table.kind == SchemaNodeKind::View {
                    SuggestionKind::View
                } else {
                    SuggestionKind::Table
                };
                let detail = if table.schema.is_empty() {
                    None
                } else {
                    Some(table.schema.clone())
                };
                if seen.insert(format!("tbl:{}.{}", table.schema, table.name)) {
                    out.push(Suggestion::new(&table.name, kind, detail, 2));
                }
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_schema() -> Vec<SchemaNode> {
        vec![SchemaNode {
            id: "schema:public".to_string(),
            label: "public".to_string(),
            kind: SchemaNodeKind::Schema,
            schema: "public".to_string(),
            detail: String::new(),
            children: vec![
                SchemaNode {
                    id: "table:public.users".to_string(),
                    label: "users".to_string(),
                    kind: SchemaNodeKind::Table,
                    schema: "public".to_string(),
                    detail: String::new(),
                    children: vec![
                        SchemaNode {
                            id: "col:users.id".to_string(),
                            label: "id".to_string(),
                            kind: SchemaNodeKind::Column,
                            schema: "public".to_string(),
                            detail: "bigint · PK".to_string(),
                            children: Vec::new(),
                        },
                        SchemaNode {
                            id: "col:users.email".to_string(),
                            label: "email".to_string(),
                            kind: SchemaNodeKind::Column,
                            schema: "public".to_string(),
                            detail: "text".to_string(),
                            children: Vec::new(),
                        },
                    ],
                },
                SchemaNode {
                    id: "table:public.orders".to_string(),
                    label: "orders".to_string(),
                    kind: SchemaNodeKind::Table,
                    schema: "public".to_string(),
                    detail: String::new(),
                    children: vec![SchemaNode {
                        id: "col:orders.total".to_string(),
                        label: "total".to_string(),
                        kind: SchemaNodeKind::Column,
                        schema: "public".to_string(),
                        detail: "numeric".to_string(),
                        children: Vec::new(),
                    }],
                },
            ],
        }]
    }

    #[test]
    fn suggests_tables_after_from() {
        let sql = "SELECT * FROM ";
        let items = complete_query(sql, sql.len(), EngineKind::Postgres, &sample_schema());
        assert!(items.iter().any(|s| s.label == "users" && s.kind == SuggestionKind::Table));
        assert!(items.iter().any(|s| s.label == "orders" && s.kind == SuggestionKind::Table));
        assert!(items.iter().any(|s| s.label == "public" && s.kind == SuggestionKind::Schema));
    }

    #[test]
    fn suggests_columns_for_table_alias_dot() {
        let sql = "SELECT u. FROM users u JOIN orders o ON o.user_id = u.id";
        let cursor = "SELECT u.".len();
        let items = complete_query(sql, cursor, EngineKind::Postgres, &sample_schema());
        assert!(items.iter().any(|s| s.label == "id" && s.kind == SuggestionKind::Column));
        assert!(items.iter().any(|s| s.label == "email" && s.kind == SuggestionKind::Column));
        assert!(!items.iter().any(|s| s.label == "total"));
    }

    #[test]
    fn suggests_tables_for_schema_dot() {
        let sql = "SELECT * FROM public.";
        let items = complete_query(sql, sql.len(), EngineKind::Postgres, &sample_schema());
        assert!(items.iter().any(|s| s.label == "users" && s.kind == SuggestionKind::Table));
        assert!(items.iter().any(|s| s.label == "orders" && s.kind == SuggestionKind::Table));
    }

    #[test]
    fn prioritizes_referenced_table_columns_in_where() {
        let sql = "SELECT * FROM users WHERE ";
        let items = complete_query(sql, sql.len(), EngineKind::Postgres, &sample_schema());
        assert!(items.iter().any(|s| s.label == "email" && s.sort_priority == 0));
        assert!(!items.iter().any(|s| s.label == "total" && s.kind == SuggestionKind::Column));
    }

    #[test]
    fn isolates_multiple_statements() {
        let sql = "SELECT * FROM orders; SELECT * FROM users WHERE ";
        let items = complete_query(sql, sql.len(), EngineKind::Postgres, &sample_schema());
        assert!(items.iter().any(|s| s.label == "email" && s.kind == SuggestionKind::Column));
        assert!(!items.iter().any(|s| s.label == "total" && s.kind == SuggestionKind::Column));
    }

    #[test]
    fn suggests_redis_commands_and_mongo_operators() {
        let redis_items = complete_query("H", 1, EngineKind::Redis, &[]);
        assert!(redis_items.iter().any(|s| s.label == "HGETALL" && s.kind == SuggestionKind::Command));

        let mongo_items = complete_query("$", 1, EngineKind::Mongo, &sample_schema());
        assert!(mongo_items.iter().any(|s| s.label == "$match" && s.kind == SuggestionKind::Operator));
        assert!(mongo_items.iter().any(|s| s.label == "users" && s.kind == SuggestionKind::Table));
    }
}
