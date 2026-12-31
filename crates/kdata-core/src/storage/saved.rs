// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use rusqlite::params;

use crate::error::Result;
use crate::models::{SavedQuery, WorkspaceTabRecord};
use crate::storage::MetadataStore;

impl MetadataStore {
    pub fn upsert_saved_query(&self, q: &SavedQuery) -> Result<()> {
        self.conn().execute(
            "INSERT INTO saved_queries (id, name, connection_id, database, sql, updated_at_unix)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                 name = excluded.name,
                 connection_id = excluded.connection_id,
                 database = excluded.database,
                 sql = excluded.sql,
                 updated_at_unix = excluded.updated_at_unix",
            params![q.id, q.name, q.connection_id, q.database, q.sql, q.updated_at_unix],
        )?;
        Ok(())
    }

    pub fn list_saved_queries(&self) -> Result<Vec<SavedQuery>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, name, connection_id, database, sql, updated_at_unix
             FROM saved_queries
             ORDER BY updated_at_unix DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(SavedQuery {
                id: row.get(0)?,
                name: row.get(1)?,
                connection_id: row.get(2)?,
                database: row.get(3)?,
                sql: row.get(4)?,
                updated_at_unix: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn delete_saved_query(&self, id: &str) -> Result<()> {
        self.conn()
            .execute("DELETE FROM saved_queries WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn save_workspace_tabs(&self, tabs: &[WorkspaceTabRecord]) -> Result<()> {
        self.conn().execute("DELETE FROM workspace_tabs", [])?;
        for tab in tabs {
            self.conn().execute(
                "INSERT INTO workspace_tabs (
                    id, kind, title, connection_id, database, schema, table_name, sql, position
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    tab.id,
                    tab.kind,
                    tab.title,
                    tab.connection_id,
                    tab.database,
                    tab.schema,
                    tab.table_name,
                    tab.sql,
                    tab.position as i64,
                ],
            )?;
        }
        Ok(())
    }

    pub fn load_workspace_tabs(&self) -> Result<Vec<WorkspaceTabRecord>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, kind, title, connection_id, database, schema, table_name, sql, position
             FROM workspace_tabs
             ORDER BY position ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let pos: i64 = row.get(8)?;
            Ok(WorkspaceTabRecord {
                id: row.get(0)?,
                kind: row.get(1)?,
                title: row.get(2)?,
                connection_id: row.get(3)?,
                database: row.get(4)?,
                schema: row.get(5)?,
                table_name: row.get(6)?,
                sql: row.get(7)?,
                position: pos.max(0) as usize,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_queries_and_workspace_tabs_round_trip() {
        let store = MetadataStore::open_in_memory().unwrap();
        let q = SavedQuery {
            id: "s1".into(),
            name: "Active Users".into(),
            connection_id: "c1".into(),
            database: "app".into(),
            sql: "SELECT * FROM users WHERE active = 1;".into(),
            updated_at_unix: 100,
        };
        store.upsert_saved_query(&q).unwrap();
        assert_eq!(store.list_saved_queries().unwrap().len(), 1);
        store.delete_saved_query("s1").unwrap();
        assert!(store.list_saved_queries().unwrap().is_empty());

        let tabs = vec![WorkspaceTabRecord {
            id: "t1".into(),
            kind: "query".into(),
            title: "Query 1".into(),
            connection_id: "c1".into(),
            database: "app".into(),
            schema: String::new(),
            table_name: String::new(),
            sql: "SELECT 1;".into(),
            position: 0,
        }];
        store.save_workspace_tabs(&tabs).unwrap();
        let loaded = store.load_workspace_tabs().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].title, "Query 1");
    }
}
