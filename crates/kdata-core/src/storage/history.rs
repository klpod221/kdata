// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use rusqlite::params;

use crate::error::Result;
use crate::models::QueryHistoryEntry;
use crate::storage::MetadataStore;

impl MetadataStore {
    pub fn record_history(&self, entry: &QueryHistoryEntry) -> Result<()> {
        self.conn().execute(
            "INSERT INTO query_history (
                id, connection_id, connection_name, database, sql,
                elapsed_ms, row_count, error, executed_at_unix
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                entry.id,
                entry.connection_id,
                entry.connection_name,
                entry.database,
                entry.sql,
                entry.elapsed_ms as i64,
                entry.row_count.map(|n| n as i64),
                entry.error,
                entry.executed_at_unix,
            ],
        )?;
        // Keep the latest 500 entries to stay lightweight.
        let _ = self.conn().execute(
            "DELETE FROM query_history WHERE id NOT IN (
                SELECT id FROM query_history ORDER BY executed_at_unix DESC LIMIT 500
            )",
            [],
        );
        Ok(())
    }

    pub fn list_history(&self, limit: usize) -> Result<Vec<QueryHistoryEntry>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, connection_id, connection_name, database, sql,
                    elapsed_ms, row_count, error, executed_at_unix
             FROM query_history
             ORDER BY executed_at_unix DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            let elapsed: i64 = row.get(5)?;
            let row_count: Option<i64> = row.get(6)?;
            Ok(QueryHistoryEntry {
                id: row.get(0)?,
                connection_id: row.get(1)?,
                connection_name: row.get(2)?,
                database: row.get(3)?,
                sql: row.get(4)?,
                elapsed_ms: elapsed.max(0) as u64,
                row_count: row_count.map(|n| n.max(0) as usize),
                error: row.get(7)?,
                executed_at_unix: row.get(8)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn clear_history(&self) -> Result<()> {
        self.conn().execute("DELETE FROM query_history", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_record_list_clear() {
        let store = MetadataStore::open_in_memory().unwrap();
        let entry = QueryHistoryEntry {
            id: "h1".into(),
            connection_id: "c1".into(),
            connection_name: "Demo".into(),
            database: "main".into(),
            sql: "SELECT 1;".into(),
            elapsed_ms: 4,
            row_count: Some(1),
            error: None,
            executed_at_unix: 1000,
        };
        store.record_history(&entry).unwrap();
        let list = store.list_history(50).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].sql, "SELECT 1;");

        store.clear_history().unwrap();
        assert!(store.list_history(50).unwrap().is_empty());
    }
}
