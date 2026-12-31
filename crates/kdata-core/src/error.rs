// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use thiserror::Error;

#[derive(Debug, Error)]
pub enum KDataError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("PostgreSQL error: {0}")]
    Postgres(#[from] tokio_postgres::Error),

    #[error("MySQL error: {0}")]
    Mysql(String),

    #[error("MSSQL error: {0}")]
    Mssql(String),

    #[error("Redis error: {0}")]
    Redis(String),

    #[error("MongoDB error: {0}")]
    Mongo(String),

    #[error("SSH tunnel error: {0}")]
    Ssh(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Vault error: {0}")]
    Vault(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Query cancelled")]
    Cancelled,

    #[error("Not implemented yet: {0}")]
    NotImplemented(String),

    #[error("Connection error: {0}")]
    Connection(String),
}

pub type Result<T> = std::result::Result<T, KDataError>;
