// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

pub const DEFAULT_ACCENT_HEX_DARK: u32 = 0x8b5cf6;
pub const DEFAULT_ACCENT_HEX_LIGHT: u32 = 0x7c3aed;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineKind {
    Sqlite,
    Postgres,
    Mysql,
    Mssql,
    Redis,
    Mongo,
}

impl EngineKind {
    pub const ALL: &'static [Self] = &[
        Self::Sqlite,
        Self::Postgres,
        Self::Mysql,
        Self::Mssql,
        Self::Redis,
        Self::Mongo,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Sqlite => "SQLite",
            Self::Postgres => "PostgreSQL",
            Self::Mysql => "MySQL",
            Self::Mssql => "MSSQL",
            Self::Redis => "Redis",
            Self::Mongo => "MongoDB",
        }
    }

    pub fn short_badge(&self) -> &'static str {
        match self {
            Self::Sqlite => "SQ",
            Self::Postgres => "PG",
            Self::Mysql => "MY",
            Self::Mssql => "MS",
            Self::Redis => "RD",
            Self::Mongo => "MG",
        }
    }

    pub fn default_port(&self) -> u16 {
        match self {
            Self::Sqlite => 0,
            Self::Postgres => 5432,
            Self::Mysql => 3306,
            Self::Mssql => 1433,
            Self::Redis => 6379,
            Self::Mongo => 27017,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Sqlite => "sqlite",
            Self::Postgres => "postgres",
            Self::Mysql => "mysql",
            Self::Mssql => "mssql",
            Self::Redis => "redis",
            Self::Mongo => "mongo",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "postgres" => Self::Postgres,
            "mysql" => Self::Mysql,
            "mssql" => Self::Mssql,
            "redis" => Self::Redis,
            "mongo" => Self::Mongo,
            _ => Self::Sqlite,
        }
    }

    pub fn is_implemented(&self) -> bool {
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EnvironmentTag {
    #[default]
    Local,
    Dev,
    Staging,
    Production,
}

impl EnvironmentTag {
    pub const ALL: &'static [Self] = &[Self::Local, Self::Dev, Self::Staging, Self::Production];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Local => "Local",
            Self::Dev => "Dev",
            Self::Staging => "Staging",
            Self::Production => "Production",
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            Self::Local => "LOCAL",
            Self::Dev => "DEV",
            Self::Staging => "STAGING",
            Self::Production => "PROD",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Dev => "dev",
            Self::Staging => "staging",
            Self::Production => "production",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "dev" => Self::Dev,
            "staging" => Self::Staging,
            "production" => Self::Production,
            _ => Self::Local,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SslMode {
    Disable,
    #[default]
    Prefer,
    Require,
    VerifyCa,
    VerifyFull,
}

impl SslMode {
    pub const ALL: &'static [Self] = &[
        Self::Disable,
        Self::Prefer,
        Self::Require,
        Self::VerifyCa,
        Self::VerifyFull,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Disable => "Disable",
            Self::Prefer => "Prefer",
            Self::Require => "Require",
            Self::VerifyCa => "Verify CA",
            Self::VerifyFull => "Verify Full",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Disable => "disable",
            Self::Prefer => "prefer",
            Self::Require => "require",
            Self::VerifyCa => "verify_ca",
            Self::VerifyFull => "verify_full",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "disable" => Self::Disable,
            "require" => Self::Require,
            "verify_ca" | "verify-ca" => Self::VerifyCa,
            "verify_full" | "verify-full" => Self::VerifyFull,
            _ => Self::Prefer,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SshAuthKind {
    #[default]
    Password,
    PrivateKey,
}

impl SshAuthKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Password => "password",
            Self::PrivateKey => "private_key",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "private_key" => Self::PrivateKey,
            _ => Self::Password,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshConfig {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_kind: SshAuthKind,
    pub private_key_path: String,
}

impl Default for SshConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            host: String::new(),
            port: 22,
            username: String::new(),
            auth_kind: SshAuthKind::Password,
            private_key_path: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionConfig {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub folder: String,
    pub engine: EngineKind,
    pub host: String,
    pub port: u16,
    /// Database name for server engines, or file path / `:memory:` for SQLite.
    pub database: String,
    pub username: String,
    #[serde(default)]
    pub ssl_mode: SslMode,
    #[serde(default)]
    pub ssl_ca_path: String,
    #[serde(default)]
    pub ssh: SshConfig,
    #[serde(default)]
    pub env_tag: EnvironmentTag,
    #[serde(default)]
    pub read_only: bool,
    pub created_at_unix: i64,
    pub updated_at_unix: i64,
}

impl ConnectionConfig {
    pub fn subtitle(&self) -> String {
        match self.engine {
            EngineKind::Sqlite => {
                if self.database.is_empty() {
                    ":memory:".to_string()
                } else {
                    self.database.clone()
                }
            }
            _ => {
                if self.database.is_empty() {
                    format!("{}:{}", self.host, self.port)
                } else {
                    format!("{}:{}/{}", self.host, self.port, self.database)
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ConnectionSecret {
    pub password: String,
    #[serde(default)]
    pub ssh_password: String,
    #[serde(default)]
    pub ssh_passphrase: String,
}
