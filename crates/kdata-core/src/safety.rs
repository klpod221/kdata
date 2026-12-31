// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::driver::split_sql_statements;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DangerKind {
    Drop,
    Truncate,
    UnscopedUpdate,
    UnscopedDelete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DangerWarning {
    pub kind: DangerKind,
    pub reason: String,
}

/// Strips SQL string literals and comments so keyword checks don't trigger on text values.
fn strip_sql_literals_and_comments(sql: &str) -> String {
    let mut out = String::with_capacity(sql.len());
    let mut chars = sql.chars().peekable();
    let mut in_single = false;
    let mut in_line_comment = false;
    let mut in_block_comment = false;

    while let Some(c) = chars.next() {
        if in_line_comment {
            if c == '\n' {
                in_line_comment = false;
                out.push('\n');
            } else {
                out.push(' ');
            }
            continue;
        }
        if in_block_comment {
            if c == '*' && chars.peek() == Some(&'/') {
                chars.next();
                in_block_comment = false;
                out.push(' ');
            }
            continue;
        }
        if in_single {
            if c == '\'' {
                if chars.peek() == Some(&'\'') {
                    chars.next();
                } else {
                    in_single = false;
                }
            }
            continue;
        }
        match c {
            '-' if chars.peek() == Some(&'-') => {
                chars.next();
                in_line_comment = true;
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                in_block_comment = true;
            }
            '\'' => {
                in_single = true;
                out.push(' ');
            }
            _ => out.push(c),
        }
    }
    out
}

fn first_keyword(stmt: &str) -> String {
    stmt.split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_uppercase()
}

/// Returns `true` if the SQL statement is expected to mutate schema or data.
pub fn is_write_statement(stmt: &str) -> bool {
    let cleaned = strip_sql_literals_and_comments(stmt);
    let kw = first_keyword(&cleaned);
    if kw.is_empty() {
        return false;
    }
    !matches!(
        kw.as_str(),
        "SELECT" | "PRAGMA" | "WITH" | "SHOW" | "EXPLAIN" | "DESCRIBE" | "DESC" | "TABLE"
    )
}

/// Inspects a SQL script for destructive operations that should require user confirmation.
pub fn inspect_sql_danger(sql: &str) -> Vec<DangerWarning> {
    let mut warnings = Vec::new();
    for raw_stmt in split_sql_statements(sql) {
        let cleaned = strip_sql_literals_and_comments(&raw_stmt);
        let upper = cleaned.to_ascii_uppercase();
        let kw = first_keyword(&upper);
        let tokens: Vec<&str> = upper.split_whitespace().collect();

        match kw.as_str() {
            "DROP" => {
                warnings.push(DangerWarning {
                    kind: DangerKind::Drop,
                    reason: "DROP statement permanently removes database objects.".to_string(),
                });
            }
            "TRUNCATE" => {
                warnings.push(DangerWarning {
                    kind: DangerKind::Truncate,
                    reason: "TRUNCATE permanently deletes all rows in the target table."
                        .to_string(),
                });
            }
            "UPDATE" if !tokens.contains(&"WHERE") => {
                warnings.push(DangerWarning {
                    kind: DangerKind::UnscopedUpdate,
                    reason: "UPDATE without a WHERE clause will modify every row in the table."
                        .to_string(),
                });
            }
            "DELETE" if !tokens.contains(&"WHERE") => {
                warnings.push(DangerWarning {
                    kind: DangerKind::UnscopedDelete,
                    reason: "DELETE without a WHERE clause will delete every row in the table."
                        .to_string(),
                });
            }
            _ => {}
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_dangerous_sql_and_ignores_safe_queries() {
        assert!(inspect_sql_danger("SELECT * FROM users WHERE name = 'DROP TABLE x'").is_empty());
        assert!(inspect_sql_danger("UPDATE users SET active = 1 WHERE id = 5;").is_empty());
        assert!(inspect_sql_danger("DELETE FROM logs WHERE created_at < '2025-01-01';").is_empty());

        let w = inspect_sql_danger("DROP TABLE users; UPDATE users SET a = 1; DELETE FROM logs;");
        assert_eq!(w.len(), 3);
        assert_eq!(w[0].kind, DangerKind::Drop);
        assert_eq!(w[1].kind, DangerKind::UnscopedUpdate);
        assert_eq!(w[2].kind, DangerKind::UnscopedDelete);

        assert!(!is_write_statement("  -- comment\nSELECT 1;"));
        assert!(is_write_statement("INSERT INTO t VALUES (1);"));
    }
}
