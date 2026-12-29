// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use chrono::Utc;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement, Render,
    SharedString, Styled, Window,
};
use kdata_core::driver::connect_driver;
use kdata_core::models::{
    ConnectionConfig, ConnectionSecret, EngineKind, EnvironmentTag, SslMode,
};
use kdata_core::uri::parse_connection_uri;
use klpod221_ui::theme::Theme;
use klpod221_ui::ui::badge::Badge;
use klpod221_ui::ui::button::Button;
use klpod221_ui::ui::modal::Modal;
use klpod221_ui::ui::size::ControlSize;
use klpod221_ui::ui::text_input::TextInput;
use uuid::Uuid;

use crate::state::{ActiveModal, AppStoreHandle};

pub struct ConnectionModal {
    editing_id: Option<String>,
    engine: EngineKind,
    ssl_mode: SslMode,
    env_tag: EnvironmentTag,
    read_only: bool,
    uri_input: Entity<TextInput>,
    name_input: Entity<TextInput>,
    host_input: Entity<TextInput>,
    port_input: Entity<TextInput>,
    db_input: Entity<TextInput>,
    user_input: Entity<TextInput>,
    pass_input: Entity<TextInput>,
    test_status: Option<(bool, String)>,
    testing: bool,
}

impl ConnectionModal {
    pub fn new(existing: Option<ConnectionConfig>, cx: &mut Context<Self>) -> Self {
        let store = AppStoreHandle::get(cx);
        let saved_pass = existing
            .as_ref()
            .map(|c| store.read(cx).vault.lock().load_secret(&c.id).password)
            .unwrap_or_default();

        let engine = existing
            .as_ref()
            .map(|c| c.engine)
            .unwrap_or(EngineKind::Sqlite);
        let ssl_mode = existing
            .as_ref()
            .map(|c| c.ssl_mode)
            .unwrap_or(SslMode::Prefer);
        let env_tag = existing
            .as_ref()
            .map(|c| c.env_tag)
            .unwrap_or(EnvironmentTag::Local);
        let read_only = existing.as_ref().map(|c| c.read_only).unwrap_or(false);

        let uri_input = cx.new(|cx| {
            TextInput::new(
                "postgres://user:pass@localhost:5432/db or sqlite:///path/to.db",
                cx,
            )
            .size(ControlSize::Sm)
        });
        let name_input = cx.new(|cx| {
            let mut t = TextInput::new("My Database", cx).size(ControlSize::Sm);
            if let Some(c) = &existing {
                t.set_value(&c.name, cx);
            }
            t
        });
        let host_input = cx.new(|cx| {
            let mut t = TextInput::new("localhost", cx).size(ControlSize::Sm);
            t.set_value(
                existing.as_ref().map(|c| c.host.as_str()).unwrap_or("localhost"),
                cx,
            );
            t
        });
        let port_input = cx.new(|cx| {
            let mut t = TextInput::new("5432", cx).size(ControlSize::Sm);
            let p = existing
                .as_ref()
                .map(|c| c.port)
                .unwrap_or_else(|| engine.default_port());
            if p > 0 {
                t.set_value(p.to_string(), cx);
            }
            t
        });
        let db_input = cx.new(|cx| {
            let mut t = TextInput::new("/path/to/database.db or :memory:", cx).size(ControlSize::Sm);
            if let Some(c) = &existing {
                t.set_value(&c.database, cx);
            }
            t
        });
        let user_input = cx.new(|cx| {
            let mut t = TextInput::new("postgres", cx).size(ControlSize::Sm);
            if let Some(c) = &existing {
                t.set_value(&c.username, cx);
            }
            t
        });
        let pass_input = cx.new(|cx| {
            let mut t = TextInput::new("Password", cx).size(ControlSize::Sm).password(true);
            if !saved_pass.is_empty() {
                t.set_value(&saved_pass, cx);
            }
            t
        });

        Self {
            editing_id: existing.map(|c| c.id),
            engine,
            ssl_mode,
            env_tag,
            read_only,
            uri_input,
            name_input,
            host_input,
            port_input,
            db_input,
            user_input,
            pass_input,
            test_status: None,
            testing: false,
        }
    }

    fn build_config(&self, cx: &gpui::App) -> (ConnectionConfig, ConnectionSecret) {
        let now = Utc::now().timestamp();
        let port = self
            .port_input
            .read(cx)
            .value()
            .trim()
            .parse::<u16>()
            .unwrap_or_else(|_| self.engine.default_port());
        let db = self.db_input.read(cx).value().trim().to_string();
        let raw_name = self.name_input.read(cx).value().trim().to_string();
        let name = if raw_name.is_empty() {
            if self.engine == EngineKind::Sqlite {
                "SQLite DB".to_string()
            } else {
                format!("{} ({})", self.engine.label(), self.host_input.read(cx).value().trim())
            }
        } else {
            raw_name
        };

        let cfg = ConnectionConfig {
            id: self
                .editing_id
                .clone()
                .unwrap_or_else(|| Uuid::new_v4().to_string()),
            name,
            folder: String::new(),
            engine: self.engine,
            host: self.host_input.read(cx).value().trim().to_string(),
            port,
            database: db,
            username: self.user_input.read(cx).value().trim().to_string(),
            ssl_mode: self.ssl_mode,
            env_tag: self.env_tag,
            read_only: self.read_only,
            created_at_unix: now,
            updated_at_unix: now,
        };
        let sec = ConnectionSecret {
            password: self.pass_input.read(cx).value().to_string(),
        };
        (cfg, sec)
    }

    fn parse_uri(&mut self, cx: &mut Context<Self>) {
        let raw = self.uri_input.read(cx).value().to_string();
        match parse_connection_uri(&raw) {
            Ok((cfg, sec)) => {
                self.engine = cfg.engine;
                self.ssl_mode = cfg.ssl_mode;
                self.name_input.update(cx, |t, cx| t.set_value(&cfg.name, cx));
                self.host_input.update(cx, |t, cx| t.set_value(&cfg.host, cx));
                self.port_input.update(cx, |t, cx| {
                    let s = if cfg.port > 0 { cfg.port.to_string() } else { String::new() };
                    t.set_value(&s, cx);
                });
                self.db_input.update(cx, |t, cx| t.set_value(&cfg.database, cx));
                self.user_input.update(cx, |t, cx| t.set_value(&cfg.username, cx));
                self.pass_input.update(cx, |t, cx| t.set_value(&sec.password, cx));
                self.test_status = Some((true, "URI parsed successfully".to_string()));
            }
            Err(err) => {
                self.test_status = Some((false, err.to_string()));
            }
        }
        cx.notify();
    }

    fn test_connection(&mut self, cx: &mut Context<Self>) {
        if self.testing {
            return;
        }
        let (cfg, sec) = self.build_config(cx);
        let rt = AppStoreHandle::get(cx).read(cx).rt.clone();
        self.testing = true;
        self.test_status = Some((true, "Testing connection...".to_string()));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    let driver = connect_driver(&cfg, &sec).await?;
                    driver.test_connection().await
                })
                .await;
            let _ = this.update(cx, |modal, cx| {
                modal.testing = false;
                modal.test_status = Some(match res {
                    Ok(Ok(info)) => (true, format!("{} ({} ms)", info.version, info.latency_ms)),
                    Ok(Err(e)) => (false, e.to_string()),
                    Err(e) => (false, format!("{e}")),
                });
                cx.notify();
            });
        })
        .detach();
    }

    fn pick_sqlite_file(&mut self, cx: &mut Context<Self>) {
        let rt = AppStoreHandle::get(cx).read(cx).rt.clone();
        cx.spawn(async move |this, cx| {
            let picked = rt
                .spawn(async move {
                    tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .add_filter("SQLite", &["db", "sqlite", "sqlite3"])
                            .pick_file()
                    })
                    .await
                    .ok()
                    .flatten()
                })
                .await
                .ok()
                .flatten();

            if let Some(path) = picked {
                let path_str = path.to_string_lossy().to_string();
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("SQLite DB")
                    .to_string();
                let _ = this.update(cx, |modal, cx| {
                    modal.db_input.update(cx, |t, cx| t.set_value(&path_str, cx));
                    if modal.name_input.read(cx).value().trim().is_empty() {
                        modal.name_input.update(cx, |t, cx| t.set_value(&name, cx));
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

fn field_row(label: &'static str, input: impl IntoElement, cx: &gpui::App) -> impl IntoElement {
    let c = Theme::active(cx).colors;
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.text_secondary)
                .child(label),
        )
        .child(input)
}

impl Render for ConnectionModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::active(cx).colors;
        let is_sqlite = self.engine == EngineKind::Sqlite;
        let engine = self.engine;
        let env_tag = self.env_tag;
        let ssl_mode = self.ssl_mode;
        let read_only = self.read_only;
        let title = if self.editing_id.is_some() {
            "Edit Connection"
        } else {
            "New Connection"
        };

        let self_ent = cx.entity().clone();
        let store_close = AppStoreHandle::get(cx);
        let store_save = store_close.clone();

        let engine_buttons: Vec<_> = EngineKind::ALL
            .iter()
            .map(|kind| {
                let k = *kind;
                let active = engine == k;
                let ent = self_ent.clone();
                let mut btn =
                    Button::new(SharedString::from(format!("eng-{}", k.as_str())), k.label())
                        .size(ControlSize::Xs)
                        .on_click(move |_, cx| {
                            ent.update(cx, |this, cx| {
                                this.engine = k;
                                if k.default_port() > 0 {
                                    this.port_input.update(cx, |t, cx| {
                                        t.set_value(k.default_port().to_string(), cx);
                                    });
                                }
                                cx.notify();
                            });
                        });
                if active {
                    btn = btn.primary();
                }
                btn
            })
            .collect();

        let env_buttons: Vec<_> = EnvironmentTag::ALL
            .iter()
            .map(|tag| {
                let t = *tag;
                let ent = self_ent.clone();
                let mut btn =
                    Button::new(SharedString::from(format!("env-{}", t.as_str())), t.label())
                        .size(ControlSize::Xs)
                        .on_click(move |_, cx| {
                            ent.update(cx, |this, cx| {
                                this.env_tag = t;
                                cx.notify();
                            });
                        });
                if env_tag == t {
                    btn = btn.active(true);
                }
                btn
            })
            .collect();

        let ssl_buttons: Vec<_> = SslMode::ALL
            .iter()
            .map(|m| {
                let mode = *m;
                let ent = self_ent.clone();
                let mut btn = Button::new(
                    SharedString::from(format!("ssl-{}", mode.as_str())),
                    mode.label(),
                )
                .size(ControlSize::Xs)
                .on_click(move |_, cx| {
                    ent.update(cx, |this, cx| {
                        this.ssl_mode = mode;
                        cx.notify();
                    });
                });
                if ssl_mode == mode {
                    btn = btn.active(true);
                }
                btn
            })
            .collect();

        let ent_parse = self_ent.clone();
        let ent_pick = self_ent.clone();
        let ent_ro = self_ent.clone();
        let ent_test = self_ent.clone();
        let ent_save = self_ent.clone();

        let body = div()
            .flex()
            .flex_col()
            .gap_3()
            // Quick URI Paste
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.text_secondary)
                            .child("Paste Connection URI"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().child(self.uri_input.clone()))
                            .child(
                                Button::new("uri-parse", "Parse")
                                    .size(ControlSize::Sm)
                                    .on_click(move |_, cx| {
                                        ent_parse.update(cx, |this, cx| this.parse_uri(cx));
                                    }),
                            ),
                    ),
            )
            // Engine selector
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.text_secondary)
                            .child("Engine"),
                    )
                    .child(div().flex().flex_wrap().gap_1p5().children(engine_buttons))
                    .when(!engine.is_implemented_v01(), |el| {
                        el.child(
                            div()
                                .mt_1()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(Badge::new("ROADMAP").xs())
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c.text_muted)
                                        .child(format!(
                                            "{} driver is scheduled on ROADMAP.md (v0.2 / v0.3).",
                                            engine.label()
                                        )),
                                ),
                        )
                    }),
            )
            .child(field_row("Connection Name", self.name_input.clone(), cx))
            .when(is_sqlite, |el| {
                el.child(field_row(
                    "Database File Path (or :memory:)",
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().child(self.db_input.clone()))
                        .child(
                            Button::new("pick-sqlite", "Browse")
                                .icon("folder-open")
                                .size(ControlSize::Sm)
                                .on_click(move |_, cx| {
                                    ent_pick.update(cx, |this, cx| this.pick_sqlite_file(cx));
                                }),
                        ),
                    cx,
                ))
            })
            .when(!is_sqlite, |el| {
                el.child(
                    div()
                        .flex()
                        .gap_2()
                        .child(div().flex_1().child(field_row("Host", self.host_input.clone(), cx)))
                        .child(div().w(px(110.0)).child(field_row("Port", self.port_input.clone(), cx))),
                )
                .child(field_row("Database", self.db_input.clone(), cx))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(div().flex_1().child(field_row("Username", self.user_input.clone(), cx)))
                        .child(div().flex_1().child(field_row("Password", self.pass_input.clone(), cx))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().text_xs().text_color(c.text_secondary).child("SSL:"))
                        .children(ssl_buttons),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().flex().items_center().gap_1p5().children(env_buttons))
                    .child(
                        Button::new(
                            "toggle-ro",
                            if read_only { "Read-Only: ON" } else { "Read-Only: OFF" },
                        )
                        .icon(if read_only { "lock" } else { "lock-keyhole" })
                        .size(ControlSize::Xs)
                        .active(read_only)
                        .on_click(move |_, cx| {
                            ent_ro.update(cx, |this, cx| {
                                this.read_only = !this.read_only;
                                cx.notify();
                            });
                        }),
                    ),
            )
            .when_some(self.test_status.clone(), |el, (ok, msg)| {
                el.child(
                    div()
                        .px_2p5()
                        .py_1p5()
                        .rounded_md()
                        .bg(if ok { c.accent_bg } else { c.btn_danger_bg })
                        .border_1()
                        .border_color(if ok { c.accent_border } else { c.btn_danger_border })
                        .text_xs()
                        .text_color(if ok { c.accent } else { c.btn_danger_text })
                        .child(msg),
                )
            });

        let footer = div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .child(
                Button::new("conn-test", if self.testing { "Testing..." } else { "Test Connection" })
                    .icon("plug-zap")
                    .size(ControlSize::Sm)
                    .on_click(move |_, cx| {
                        ent_test.update(cx, |this, cx| this.test_connection(cx));
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("conn-cancel", "Cancel")
                            .size(ControlSize::Sm)
                            .ghost()
                            .on_click(move |_, cx| {
                                store_close.update(cx, |s, cx| {
                                    s.active_modal = ActiveModal::None;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("conn-save", "Save & Connect")
                            .size(ControlSize::Sm)
                            .primary()
                            .on_click(move |_, cx| {
                                let (cfg, sec) = ent_save.read(cx).build_config(cx);
                                store_save.update(cx, |s, cx| {
                                    s.active_modal = ActiveModal::None;
                                    s.upsert_connection(cfg, sec, cx);
                                });
                            }),
                    ),
            );

        Modal::new(title, px(560.0), px(680.0), body)
            .icon("database")
            .footer(footer)
            .on_close(move |_, cx| {
                AppStoreHandle::get(cx).update(cx, |s, cx| {
                    s.active_modal = ActiveModal::None;
                    cx.notify();
                });
            })
    }
}
