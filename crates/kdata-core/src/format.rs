// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

const CLAUSE_KEYWORDS: &[&str] = &[
    "SELECT",
    "FROM",
    "WHERE",
    "INNER JOIN",
    "LEFT JOIN",
    "RIGHT JOIN",
    "FULL JOIN",
    "CROSS JOIN",
    "JOIN",
    "ON",
    "GROUP BY",
    "ORDER BY",
    "HAVING",
    "LIMIT",
    "OFFSET",
    "VALUES",
    "SET",
    "UNION ALL",
    "UNION",
    "AND",
    "OR",
];

/// Lightweight SQL formatter that uppercases major clauses and places them on clean lines
/// while preserving single-quoted string literals.
pub fn format_sql(sql: &str) -> String {
    let trimmed = sql.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let mut out = String::with_capacity(trimmed.len() + 32);
    let mut i = 0;
    let bytes = trimmed.as_bytes();
    let mut pending_space = false;

    while i < bytes.len() {
        let ch = trimmed[i..].chars().next().unwrap();
        if ch == '\'' || ch == '"' {
            if pending_space && !out.ends_with('\n') && !out.is_empty() {
                out.push(' ');
            }
            pending_space = false;
            let quote = ch;
            out.push(ch);
            i += ch.len_utf8();
            while i < bytes.len() {
                let c2 = trimmed[i..].chars().next().unwrap();
                out.push(c2);
                i += c2.len_utf8();
                if c2 == quote {
                    if i < bytes.len() && trimmed[i..].starts_with(quote) {
                        out.push(quote);
                        i += quote.len_utf8();
                    } else {
                        break;
                    }
                }
            }
            continue;
        }

        if ch.is_whitespace() {
            pending_space = true;
            i += ch.len_utf8();
            continue;
        }

        if ch == ';' {
            out.push_str(";\n");
            pending_space = false;
            i += 1;
            continue;
        }

        let rest = &trimmed[i..];
        let at_word_boundary = i == 0 || pending_space || out.ends_with('(') || out.ends_with('\n');
        let mut matched_kw: Option<&str> = None;
        if at_word_boundary {
            for kw in CLAUSE_KEYWORDS {
                if rest.len() >= kw.len() && rest[..kw.len()].eq_ignore_ascii_case(kw) {
                    let after_ok = rest.len() == kw.len()
                        || rest[kw.len()..]
                            .chars()
                            .next()
                            .is_some_and(|c| !c.is_alphanumeric() && c != '_');
                    if after_ok {
                        matched_kw = Some(kw);
                        break;
                    }
                }
            }
        }

        if let Some(kw) = matched_kw {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            if matches!(kw, "AND" | "OR" | "ON") {
                out.push_str("  ");
            }
            out.push_str(kw);
            pending_space = false;
            i += kw.len();
            continue;
        }

        if pending_space && !out.is_empty() && !out.ends_with('\n') && !out.ends_with('(') {
            out.push(' ');
        }
        pending_space = false;
        out.push(ch);
        i += ch.len_utf8();
    }

    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_select_query_clauses() {
        let formatted =
            format_sql("select id, name from users where active = 1 and name = 'from where' order by id limit 10;");
        assert!(formatted.starts_with("SELECT id, name\nFROM users\nWHERE active = 1"));
        assert!(formatted.contains("'from where'"));
        assert!(formatted.contains("\nORDER BY id\nLIMIT 10;"));
    }
}
