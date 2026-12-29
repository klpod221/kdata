// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SchemaNodeKind {
    Database,
    Schema,
    Table,
    View,
    Column,
    Index,
    ForeignKey,
}

impl SchemaNodeKind {
    pub fn icon_name(&self) -> &'static str {
        match self {
            Self::Database => "database",
            Self::Schema => "layers",
            Self::Table => "layout-grid",
            Self::View => "eye",
            Self::Column => "hash",
            Self::Index => "zap",
            Self::ForeignKey => "key",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaNode {
    pub id: String,
    pub label: String,
    pub kind: SchemaNodeKind,
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub children: Vec<SchemaNode>,
}
