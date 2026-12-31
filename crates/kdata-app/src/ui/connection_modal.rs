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
    ConnectionConfig, ConnectionSecret, EngineKind, EnvironmentTag, SshAuthKind, SshConfig,
    SslMode,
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
    ssh_enabled: bool,
    ssh_auth_kind: SshAuthKind,
    uri_input: Entity<TextInput>,
    name_input: Entity<TextInput>,
    host_input: Entity<TextInput>,
    port_input: Entity<TextInput>,
    db_input: Entity<TextInput>,
    user_input: Entity<TextInput>,
    pass_input: Entity<TextInput>,
    ca_input: Entity<TextInput>,
    ssh_host_input: Entity<TextInput>,
    ssh_port_input: Entity<TextInput>,
    ssh_user_input: Entity<TextInput>,
    ssh_pass_input: Entity<TextInput>,
    ssh_key_input: Entity<TextInput>,
    ssh_passphrase_input: Entity<TextInput>,
    test_status: Option<(bool, String)>,
    testing: bool,
}

impl ConnectionModal {
    pub fn new(existing: Option<ConnectionConfig>, cx: &mut Context<Self>) -> Self {
        let store = AppStoreHandle::get(cx);
        let saved_secret = existing
            .as_ref()
            .map(|c| store.read(cx).vault.lock().load_secret(&c.id))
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
        let ssh = existing.as_ref().map(|c| c.ssh.clone()).unwrap_or_default();

        let uri_input = cx.new(|cx| {
            TextInput::new(
                "postgres://... | mysql://... | mssql://... | sqlite:///path.db",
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
            let mut t = TextInput::new("postgres / root / sa", cx).size(ControlSize::Sm);
            if let Some(c) = &existing {
                t.set_value(&c.username, cx);
            }
            t
        });
        let pass_input = cx.new(|cx| {
            let mut t = TextInput::new("Password", cx)
                .size(ControlSize::Sm)
                .password(true);
            if !saved_secret.password.is_empty() {
                t.set_value(&saved_secret.password, cx);
            }
            t
        });
        let ca_input = cx.new(|cx| {
            let mut t = TextInput::new("Optional CA cert PEM path", cx).size(ControlSize::Sm);
            if let Some(c) = &existing {
                t.set_value(&c.ssl_ca_path, cx);
            }
            t
        });
        let ssh_host_input = cx.new(|cx| {
            let mut t = TextInput::new("bastion.example.com", cx).size(ControlSize::Sm);
            t.set_value(&ssh.host, cx);
            t
        });
        let ssh_port_input = cx.new(|cx| {
            let mut t = TextInput::new("22", cx).size(ControlSize::Sm);
            t.set_value(if ssh.port == 0 { "22".to_string() } else { ssh.port.to_string() }, cx);
            t
        });
        let ssh_user_input = cx.new(|cx| {
            let mut t = TextInput::new("ubuntu", cx).size(ControlSize::Sm);
            t.set_value(&ssh.username, cx);
            t
        });
        let ssh_pass_input = cx.new(|cx| {
            let mut t = TextInput::new("SSH Password", cx)
                .size(ControlSize::Sm)
                .password(true);
            t.set_value(&saved_secret.ssh_password, cx);
            t
        });
        let ssh_key_input = cx.new(|cx| {
            let mut t = TextInput::new("~/.ssh/id_ed25519", cx).size(ControlSize::Sm);
            t.set_value(&ssh.private_key_path, cx);
            t
        });
        let ssh_passphrase_input = cx.new(|cx| {
            let mut t = TextInput::new("Key passphrase (optional)", cx)
                .size(ControlSize::Sm)
                .password(true);
            t.set_value(&saved_secret.ssh_passphrase, cx);
            t
        });

        Self {
            editing_id: existing.map(|c| c.id),
            engine,
            ssl_mode,
            env_tag,
            read_only,
            ssh_enabled: ssh.enabled,
            ssh_auth_kind: ssh.auth_kind,
            uri_input,
            name_input,
            host_input,
            port_input,
            db_input,
            user_input,
            pass_input,
            ca_input,
            ssh_host_input,
            ssh_port_input,
            ssh_user_input,
            ssh_pass_input,
            ssh_key_input,
            ssh_passphrase_input,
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
        let ssh_port = self
            .ssh_port_input
            .read(cx)
            .value()
            .trim()
            .parse::<u16>()
            .unwrap_or(22);
        let db = self.db_input.read(cx).value().trim().to_string();
        let raw_name = self.name_input.read(cx).value().trim().to_string();
        let name = if raw_name.is_empty() {
            if self.engine == EngineKind::Sqlite {
                "SQLite DB".to_string()
            } else {
                format!(
                    "{} ({})",
                    self.engine.label(),
                    self.host_input.read(cx).value().trim()
                )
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
            ssl_ca_path: self.ca_input.read(cx).value().trim().to_string(),
            ssh: SshConfig {
                enabled: self.ssh_enabled,
                host: self.ssh_host_input.read(cx).value().trim().to_string(),
                port: ssh_port,
                username: self.ssh_user_input.read(cx).value().trim().to_string(),
                auth_kind: self.ssh_auth_kind,
                private_key_path: self.ssh_key_input.read(cx).value().trim().to_string(),
            },
            env_tag: self.env_tag,
            read_only: self.read_only,
            created_at_unix: now,
            updated_at_unix: now,
        };
        let sec = ConnectionSecret {
            password: self.pass_input.read(cx).value().to_string(),
            ssh_password: self.ssh_pass_input.read(cx).value().to_string(),
            ssh_passphrase: self.ssh_passphrase_input.read(cx).value().to_string(),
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
                    let s = if cfg.port > 0 {
                        cfg.port.to_string()
                    } else {
                        String::new()
                    };
                    t.set_value(&s, cx);
                });
                self.db_input
                    .update(cx, |t, cx| t.set_value(&cfg.database, cx));
                self.user_input
                    .update(cx, |t, cx| t.set_value(&cfg.username, cx));
                self.pass_input
                    .update(cx, |t, cx| t.set_value(&sec.password, cx));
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

    fn pick_file_into(
        target: Entity<TextInput>,
        title: &'static str,
        exts: &'static [&'static str],
        set_name: bool,
        cx: &mut Context<Self>,
    ) {
        let rt = AppStoreHandle::get(cx).read(cx).rt.clone();
        cx.spawn(async move |this, cx| {
            let picked = rt
                .spawn(async move {
                    tokio::task::spawn_blocking(move || {
                        let mut dlg = rfd::FileDialog::new();
                        if !exts.is_empty() {
                            dlg = dlg.add_filter(title, exts);
                        }
                        dlg.pick_file()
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
                    target.update(cx, |t, cx| t.set_value(&path_str, cx));
                    if set_name && modal.name_input.read(cx).value().trim().is_empty() {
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
        let ssh_enabled = self.ssh_enabled;
        let ssh_auth = self.ssh_auth_kind;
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
                if engine == k {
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
        let ent_pick_db = self_ent.clone();
        let ent_pick_ca = self_ent.clone();
        let ent_pick_key = self_ent.clone();
        let ent_ro = self_ent.clone();
        let ent_ssh_toggle = self_ent.clone();
        let ent_ssh_pw = self_ent.clone();
        let ent_ssh_key = self_ent.clone();
        let ent_test = self_ent.clone();
        let ent_save = self_ent.clone();
        let db_input_for_pick = self.db_input.clone();
        let ca_input_for_pick = self.ca_input.clone();
        let key_input_for_pick = self.ssh_key_input.clone();

        let body = div()
            .flex()
            .flex_col()
            .gap_3()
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
                    .when(!engine.is_implemented(), |el| {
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
                                            "{} driver is scheduled on ROADMAP.md (v0.3.0).",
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
                                    ent_pick_db.update(cx, |_this, cx| {
                                        Self::pick_file_into(
                                            db_input_for_pick.clone(),
                                            "SQLite",
                                            &["db", "sqlite", "sqlite3"],
                                            true,
                                            cx,
                                        );
                                    });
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
                        .flex_wrap()
                        .items_center()
                        .gap_1p5()
                        .child(div().text_xs().text_color(c.text_secondary).child("SSL:"))
                        .children(ssl_buttons),
                )
                .when(ssl_mode != SslMode::Disable, |el| {
                    el.child(field_row(
                        "Custom CA Certificate (optional)",
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().child(self.ca_input.clone()))
                            .child(
                                Button::new("pick-ca", "Browse")
                                    .icon("folder-open")
                                    .size(ControlSize::Sm)
                                    .on_click(move |_, cx| {
                                        ent_pick_ca.update(cx, |_this, cx| {
                                            Self::pick_file_into(
                                                ca_input_for_pick.clone(),
                                                "CA Certificate",
                                                &["pem", "crt", "cer"],
                                                false,
                                                cx,
                                            );
                                        });
                                    }),
                            ),
                        cx,
                    ))
                })
                // SSH Tunnel
                .child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(c.border_subtle)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(c.text_secondary)
                                        .child("SSH Tunnel"),
                                )
                                .child(
                                    Button::new(
                                        "toggle-ssh",
                                        if ssh_enabled { "Enabled" } else { "Disabled" },
                                    )
                                    .icon("shield")
                                    .size(ControlSize::Xs)
                                    .active(ssh_enabled)
                                    .on_click(move |_, cx| {
                                        ent_ssh_toggle.update(cx, |this, cx| {
                                            this.ssh_enabled = !this.ssh_enabled;
                                            cx.notify();
                                        });
                                    }),
                                ),
                        )
                        .when(ssh_enabled, |el| {
                            el.child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        div().flex_1().child(field_row(
                                            "SSH Host",
                                            self.ssh_host_input.clone(),
                                            cx,
                                        )),
                                    )
                                    .child(
                                        div().w(px(90.0)).child(field_row(
                                            "Port",
                                            self.ssh_port_input.clone(),
                                            cx,
                                        )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div().flex_1().child(field_row(
                                            "SSH Username",
                                            self.ssh_user_input.clone(),
                                            cx,
                                        )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .pt_4()
                                            .child(
                                                Button::new("ssh-auth-pw", "Password")
                                                    .size(ControlSize::Xs)
                                                    .active(ssh_auth == SshAuthKind::Password)
                                                    .on_click(move |_, cx| {
                                                        ent_ssh_pw.update(cx, |this, cx| {
                                                            this.ssh_auth_kind = SshAuthKind::Password;
                                                            cx.notify();
                                                        });
                                                    }),
                                            )
                                            .child(
                                                Button::new("ssh-auth-key", "Private Key")
                                                    .size(ControlSize::Xs)
                                                    .active(ssh_auth == SshAuthKind::PrivateKey)
                                                    .on_click(move |_, cx| {
                                                        ent_ssh_key.update(cx, |this, cx| {
                                                            this.ssh_auth_kind =
                                                                SshAuthKind::PrivateKey;
                                                            cx.notify();
                                                        });
                                                    }),
                                            ),
                                    ),
                            )
                            .when(ssh_auth == SshAuthKind::Password, |el| {
                                el.child(field_row("SSH Password", self.ssh_pass_input.clone(), cx))
                            })
                            .when(ssh_auth == SshAuthKind::PrivateKey, |el| {
                                el.child(field_row(
                                    "Private Key Path",
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(div().flex_1().child(self.ssh_key_input.clone()))
                                        .child(
                                            Button::new("pick-ssh-key", "Browse")
                                                .icon("key")
                                                .size(ControlSize::Sm)
                                                .on_click(move |_, cx| {
                                                    ent_pick_key.update(cx, |_this, cx| {
                                                        Self::pick_file_into(
                                                            key_input_for_pick.clone(),
                                                            "SSH Key",
                                                            &[],
                                                            false,
                                                            cx,
                                                        );
                                                    });
                                                }),
                                        ),
                                    cx,
                                ))
                                .child(field_row(
                                    "Key Passphrase",
                                    self.ssh_passphrase_input.clone(),
                                    cx,
                                ))
                            })
                        }),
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
                Button::new(
                    "conn-test",
                    if self.testing {
                        "Testing..."
                    } else {
                        "Test Connection"
                    },
                )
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

        Modal::new(title, px(600.0), px(740.0), body)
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
