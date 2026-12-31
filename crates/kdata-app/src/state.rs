// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui::{App, Context, Entity, Global};
use kdata_core::driver::{connect_driver, DatabaseDriver};
use kdata_core::models::{
    AppSettings, ConnectionConfig, ConnectionSecret, QueryHistoryEntry, SavedQuery, SchemaNode,
    ServerInfo, DEFAULT_ACCENT_HEX_DARK, DEFAULT_ACCENT_HEX_LIGHT,
};
use kdata_core::storage::MetadataStore;
use kdata_core::vault::CredentialVault;
use klpod221_core::updater::{check_github_latest, UpdateInfo};
use klpod221_gpui::{apply_theme, TokioRuntime};
use klpod221_ui::ui::toast::{ToastKind, ToastMessage};
use parking_lot::Mutex;

pub struct AppStoreHandle(pub Entity<AppStore>);
impl Global for AppStoreHandle {}

impl AppStoreHandle {
    pub fn get(cx: &App) -> Entity<AppStore> {
        cx.global::<Self>().0.clone()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveModal {
    None,
    Connection(Option<Box<ConnectionConfig>>),
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Error,
}

pub struct AppStore {
    pub rt: TokioRuntime,
    pub metadata: Arc<Mutex<MetadataStore>>,
    pub vault: Arc<Mutex<CredentialVault>>,
    pub settings: AppSettings,
    pub connections: Vec<ConnectionConfig>,
    pub active_drivers: HashMap<String, Arc<dyn DatabaseDriver>>,
    pub server_infos: HashMap<String, ServerInfo>,
    pub schema_trees: HashMap<String, Vec<SchemaNode>>,
    pub expanded_nodes: HashSet<String>,
    pub connecting_ids: HashSet<String>,
    pub history: Vec<QueryHistoryEntry>,
    pub saved_queries: Vec<SavedQuery>,
    pub active_modal: ActiveModal,
    pub show_history: bool,
    pub show_palette: bool,
    pub sidebar_open: bool,
    pub sidebar_width: f32,
    pub status_text: String,
    pub toasts: Vec<ToastMessage>,
    next_toast_id: u64,
    pub update_state: UpdateState,
    pub update_info: Option<UpdateInfo>,
    pub update_message: String,
}

impl AppStore {
    pub fn new(
        rt: TokioRuntime,
        metadata: Arc<Mutex<MetadataStore>>,
        vault: Arc<Mutex<CredentialVault>>,
        settings: AppSettings,
        connections: Vec<ConnectionConfig>,
        history: Vec<QueryHistoryEntry>,
        saved_queries: Vec<SavedQuery>,
    ) -> Self {
        Self {
            rt,
            metadata,
            vault,
            settings,
            connections,
            active_drivers: HashMap::new(),
            server_infos: HashMap::new(),
            schema_trees: HashMap::new(),
            expanded_nodes: HashSet::new(),
            connecting_ids: HashSet::new(),
            history,
            saved_queries,
            active_modal: ActiveModal::None,
            show_history: false,
            show_palette: false,
            sidebar_open: true,
            sidebar_width: 260.0,
            status_text: "Ready".to_string(),
            toasts: Vec::new(),
            next_toast_id: 1,
            update_state: UpdateState::Idle,
            update_info: None,
            update_message: String::new(),
        }
    }

    pub fn push_toast(&mut self, kind: ToastKind, text: impl Into<String>, cx: &mut Context<Self>) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push(ToastMessage {
            id,
            kind,
            text: text.into(),
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
        cx.notify();
    }

    pub fn dismiss_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        self.toasts.retain(|t| t.id != id);
        cx.notify();
    }

    pub fn save_settings(&mut self, settings: AppSettings, cx: &mut Context<Self>) {
        self.settings = settings.clone();
        let save_res = self.metadata.lock().save_settings(&settings);
        if let Err(e) = save_res {
            self.push_toast(ToastKind::Error, format!("Failed to save settings: {e}"), cx);
        }
        cx.notify();
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        cx.notify();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        let mut next = self.settings.clone();
        let to_light = next.theme_mode != "light";
        next.theme_mode = if to_light {
            "light".to_string()
        } else {
            "dark".to_string()
        };
        if next.accent_hex == 0
            || next.accent_hex == DEFAULT_ACCENT_HEX_DARK
            || next.accent_hex == DEFAULT_ACCENT_HEX_LIGHT
        {
            next.accent_hex = if to_light {
                DEFAULT_ACCENT_HEX_LIGHT
            } else {
                DEFAULT_ACCENT_HEX_DARK
            };
        }
        let accent = next.accent_hex;
        self.save_settings(next, cx);
        apply_theme(cx, to_light, accent);
    }

    pub fn update_accent(&mut self, hex: u32, cx: &mut Context<Self>) {
        let mut next = self.settings.clone();
        let is_light = next.theme_mode == "light";
        next.accent_hex = hex;
        self.save_settings(next, cx);
        apply_theme(cx, is_light, hex);
    }

    pub fn upsert_connection(
        &mut self,
        cfg: ConnectionConfig,
        secret: ConnectionSecret,
        cx: &mut Context<Self>,
    ) {
        let save_res = self.metadata.lock().upsert_connection(&cfg);
        if let Err(e) = save_res {
            self.push_toast(ToastKind::Error, format!("Save failed: {e}"), cx);
            return;
        }
        let vault_res = self.vault.lock().save_secret(&cfg.id, &secret);
        if let Err(e) = vault_res {
            self.push_toast(ToastKind::Error, format!("Vault save failed: {e}"), cx);
        }
        self.connections = self.metadata.lock().list_connections().unwrap_or_default();
        self.active_drivers.remove(&cfg.id);
        self.push_toast(ToastKind::Success, format!("Saved connection '{}'", cfg.name), cx);
        self.connect_connection(cfg.id, cx);
    }

    pub fn delete_connection(&mut self, id: &str, cx: &mut Context<Self>) {
        let _ = self.metadata.lock().delete_connection(id);
        let _ = self.vault.lock().delete_secret(id);
        self.active_drivers.remove(id);
        self.server_infos.remove(id);
        self.schema_trees.remove(id);
        self.connections.retain(|c| c.id != id);
        self.push_toast(ToastKind::Info, "Connection removed", cx);
        cx.notify();
    }

    pub fn disconnect_connection(&mut self, id: &str, cx: &mut Context<Self>) {
        self.active_drivers.remove(id);
        self.server_infos.remove(id);
        self.status_text = "Disconnected".to_string();
        cx.notify();
    }

    pub fn connect_connection(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(cfg) = self.connections.iter().find(|c| c.id == id).cloned() else {
            return;
        };
        if self.connecting_ids.contains(&id) {
            return;
        }
        let secret = self.vault.lock().load_secret(&id);
        self.connecting_ids.insert(id.clone());
        self.status_text = format!("Connecting to {}...", cfg.name);
        cx.notify();

        let rt = self.rt.clone();
        let conn_name = cfg.name.clone();
        cx.spawn(async move |this, cx| {
            let result = rt
                .spawn(async move {
                    let driver = connect_driver(&cfg, &secret).await?;
                    let info = driver.test_connection().await?;
                    let tree = driver.list_schema_tree().await.unwrap_or_default();
                    Ok::<_, kdata_core::error::KDataError>((driver, info, tree))
                })
                .await;

            let _ = this.update(cx, |store, cx| {
                store.connecting_ids.remove(&id);
                match result {
                    Ok(Ok((driver, info, tree))) => {
                        for node in &tree {
                            store.expanded_nodes.insert(format!("{id}:{}", node.id));
                        }
                        store.status_text = format!(
                            "Connected: {} ({} ms)",
                            info.version, info.latency_ms
                        );
                        store.active_drivers.insert(id.clone(), driver);
                        store.server_infos.insert(id.clone(), info);
                        store.schema_trees.insert(id.clone(), tree);
                        store.expanded_nodes.insert(format!("conn:{id}"));
                        store.push_toast(
                            ToastKind::Success,
                            format!("Connected to {conn_name}"),
                            cx,
                        );
                    }
                    Ok(Err(err)) => {
                        store.status_text = format!("Connection failed: {err}");
                        store.push_toast(ToastKind::Error, err.to_string(), cx);
                    }
                    Err(join_err) => {
                        store.status_text = format!("Connection task failed: {join_err}");
                        store.push_toast(ToastKind::Error, format!("{join_err}"), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn refresh_schema(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(driver) = self.active_drivers.get(&id).cloned() else {
            self.connect_connection(id, cx);
            return;
        };
        let rt = self.rt.clone();
        self.status_text = "Refreshing schema...".to_string();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = rt.spawn(async move { driver.list_schema_tree().await }).await;
            let _ = this.update(cx, |store, cx| {
                match res {
                    Ok(Ok(tree)) => {
                        store.schema_trees.insert(id, tree);
                        store.status_text = "Schema refreshed".to_string();
                    }
                    Ok(Err(err)) => {
                        store.status_text = format!("Schema refresh failed: {err}");
                        store.push_toast(ToastKind::Error, err.to_string(), cx);
                    }
                    Err(err) => {
                        store.push_toast(ToastKind::Error, format!("{err}"), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn record_history(&mut self, entry: QueryHistoryEntry, cx: &mut Context<Self>) {
        let _ = self.metadata.lock().record_history(&entry);
        self.history.insert(0, entry);
        if self.history.len() > 500 {
            self.history.truncate(500);
        }
        cx.notify();
    }

    pub fn clear_history(&mut self, cx: &mut Context<Self>) {
        let _ = self.metadata.lock().clear_history();
        self.history.clear();
        cx.notify();
    }

    pub fn save_query(&mut self, query: SavedQuery, cx: &mut Context<Self>) {
        let res = self.metadata.lock().upsert_saved_query(&query);
        if let Err(e) = res {
            self.push_toast(ToastKind::Error, format!("Failed to save query: {e}"), cx);
            return;
        }
        self.saved_queries = self.metadata.lock().list_saved_queries().unwrap_or_default();
        self.push_toast(ToastKind::Success, format!("Saved '{}'", query.name), cx);
    }

    pub fn delete_saved_query(&mut self, id: &str, cx: &mut Context<Self>) {
        let _ = self.metadata.lock().delete_saved_query(id);
        self.saved_queries.retain(|q| q.id != id);
        cx.notify();
    }

    pub fn check_for_updates(&mut self, silent: bool, cx: &mut Context<Self>) {
        if self.update_state == UpdateState::Checking {
            return;
        }
        self.update_state = UpdateState::Checking;
        if !silent {
            self.update_message = "Checking GitHub Releases...".to_string();
        }
        cx.notify();

        let current = env!("CARGO_PKG_VERSION").to_string();
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
        let res = rt
            .spawn(async move { check_github_latest("klpod221/kdata", &current).await })
            .await;
        let _ = this.update(cx, |store, cx| {
            match res {
                Ok(Ok(info)) if info.available => {
                    store.update_state = UpdateState::Idle;
                    store.update_message = format!("Update available: v{}", info.latest_version);
                    store.update_info = Some(info);
                }
                Ok(Ok(_)) => {
                    store.update_state = UpdateState::UpToDate;
                    store.update_info = None;
                    if !silent {
                        store.update_message = "You are on the latest version.".to_string();
                    }
                }
                Ok(Err(e)) => {
                    store.update_state = UpdateState::Error;
                    if !silent {
                        store.update_message = format!("Update check failed: {e}");
                    }
                }
                Err(e) => {
                    store.update_state = UpdateState::Error;
                    if !silent {
                        store.update_message = format!("Update task failed: {e}");
                    }
                }
            }
            cx.notify();
        });
        })
        .detach();
    }
}
