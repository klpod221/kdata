// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod assets;
mod state;
mod ui;

use std::sync::Arc;

use gpui::{
    actions, px, size, App, AppContext, Bounds, Menu, MenuItem, WindowBounds, WindowOptions,
};
use kdata_core::models::DEFAULT_ACCENT_HEX_DARK;
use kdata_core::storage::MetadataStore;
use kdata_core::vault::CredentialVault;
use klpod221_core::logging::{self, LogConfig};
use klpod221_gpui::{apply_theme, TokioRuntime};
use klpod221_ui::ui::context_menu::{ContextMenuStore, ContextMenuStoreHandle};
use klpod221_ui::{CompositeAssetSource, UiKitAssets};
use parking_lot::Mutex;

use crate::assets::KDataAssets;
use crate::state::{AppStore, AppStoreHandle};
use crate::ui::shell::AppShell;

actions!(kdata, [Quit]);

fn open_main_window(cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
    let window_options = WindowOptions {
        app_id: Some("com.klpod221.KData".to_string()),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(gpui::TitlebarOptions {
            title: Some("KData".into()),
            ..Default::default()
        }),
        ..Default::default()
    };

    let task = cx.open_window(window_options, move |window, cx| {
        cx.new(|cx| AppShell::new(window, cx))
    });
    cx.spawn(async move |_cx| {
        if let Err(e) = task.await {
            log::error!("Failed to open KData window: {e}");
        }
    })
    .detach();
    cx.activate(true);
}

fn main() {
    let _log_guard = logging::init(&LogConfig::new(
        "com.klpod221.kdata",
        "kdata.log",
        "warn,kdata=info,kdata_core=info,klpod221_ui=info",
    ));

    let rt = TokioRuntime::new("kdata-tokio", 8).expect("failed to start Tokio runtime");
    let data_dir = dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("kdata");
    let db_path = data_dir.join("kdata.db");

    let metadata = MetadataStore::open(&db_path).expect("failed to open KData metadata store");
    let vault = CredentialVault::open(&data_dir).expect("failed to open KData credential vault");
    let settings = metadata.load_settings();
    let connections = metadata.list_connections().unwrap_or_default();
    let history = metadata.list_history(200).unwrap_or_default();
    let saved_queries = metadata.list_saved_queries().unwrap_or_default();

    let metadata = Arc::new(Mutex::new(metadata));
    let vault = Arc::new(Mutex::new(vault));

    let app = gpui_platform::application().with_assets(CompositeAssetSource::new(
        KDataAssets,
        UiKitAssets,
    ));
    app.run(move |cx: &mut App| {
        let is_light = settings.theme_mode == "light";
        let accent = if settings.accent_hex == 0 {
            DEFAULT_ACCENT_HEX_DARK
        } else {
            settings.accent_hex
        };
        apply_theme(cx, is_light, accent);

        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.set_menus(vec![Menu {
            name: "KData".into(),
            items: vec![MenuItem::action("Quit KData", Quit)],
            disabled: false,
        }]);

        let store = cx.new(|_| {
            AppStore::new(
                rt.clone(),
                metadata.clone(),
                vault.clone(),
                settings,
                connections,
                history,
                saved_queries,
            )
        });
        let store_for_upd = store.clone();
        cx.set_global(AppStoreHandle(store));

        let ctx_menu = cx.new(|_| ContextMenuStore::default());
        cx.set_global(ContextMenuStoreHandle(ctx_menu));

        open_main_window(cx);
        store_for_upd.update(cx, |s, cx| s.check_for_updates(true, cx));
    });
}
