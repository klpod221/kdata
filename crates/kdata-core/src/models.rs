// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod connection;
pub mod history;
pub mod query;
pub mod schema;

pub use connection::{
    ConnectionConfig, ConnectionSecret, EngineKind, EnvironmentTag, SshAuthKind, SshConfig,
    SslMode, DEFAULT_ACCENT_HEX_DARK, DEFAULT_ACCENT_HEX_LIGHT,
};
pub use history::{AppSettings, QueryHistoryEntry, SavedQuery, WorkspaceTabRecord};
pub use query::{
    CellValue, ColumnMeta, ForeignKeyInfo, QueryResult, RowMutation, ServerInfo, TableMetadata,
    TablePageQuery, TableTarget, generate_mutation_sql, quote_ident_for, sql_literal,
};
pub use schema::{SchemaNode, SchemaNodeKind};
