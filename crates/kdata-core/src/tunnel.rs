// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;
use std::time::Duration;

use russh::client;
use russh::keys::{PrivateKeyWithHashAlg, load_secret_key};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use crate::error::{KDataError, Result};
use crate::models::{ConnectionSecret, SshAuthKind, SshConfig};

struct TunnelClientHandler;

impl client::Handler for TunnelClientHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        _server_public_key: &russh::keys::PublicKeyOrCertificate,
    ) -> std::result::Result<bool, Self::Error> {
        Ok(true)
    }
}

/// Local TCP port forwarder backed by an in-process `russh` SSH session.
/// Shuts down automatically when dropped.
pub struct SshTunnel {
    local_port: u16,
    shutdown: CancellationToken,
}

impl SshTunnel {
    pub fn local_port(&self) -> u16 {
        self.local_port
    }

    pub async fn start(
        ssh: &SshConfig,
        secret: &ConnectionSecret,
        remote_host: &str,
        remote_port: u16,
    ) -> Result<Self> {
        if ssh.host.trim().is_empty() {
            return Err(KDataError::Ssh("SSH host is required".into()));
        }
        let ssh_port = if ssh.port == 0 { 22 } else { ssh.port };
        let config = Arc::new(client::Config {
            inactivity_timeout: Some(Duration::from_secs(300)),
            keepalive_interval: Some(Duration::from_secs(30)),
            ..Default::default()
        });

        let mut session = client::connect(config, (ssh.host.trim(), ssh_port), TunnelClientHandler)
            .await
            .map_err(|e| KDataError::Ssh(format!("SSH connect failed: {e}")))?;

        let auth_res = match ssh.auth_kind {
            SshAuthKind::Password => session
                .authenticate_password(ssh.username.trim(), &secret.ssh_password)
                .await
                .map_err(|e| KDataError::Ssh(format!("SSH password auth failed: {e}")))?,
            SshAuthKind::PrivateKey => {
                if ssh.private_key_path.trim().is_empty() {
                    return Err(KDataError::Ssh("SSH private key path is required".into()));
                }
                let passphrase = (!secret.ssh_passphrase.is_empty())
                    .then_some(secret.ssh_passphrase.as_str());
                let key = load_secret_key(ssh.private_key_path.trim(), passphrase)
                    .map_err(|e| KDataError::Ssh(format!("Failed to load SSH key: {e}")))?;
                let hash_alg = session
                    .best_supported_rsa_hash()
                    .await
                    .ok()
                    .flatten()
                    .flatten();
                session
                    .authenticate_publickey(
                        ssh.username.trim(),
                        PrivateKeyWithHashAlg::new(Arc::new(key), hash_alg),
                    )
                    .await
                    .map_err(|e| KDataError::Ssh(format!("SSH key auth failed: {e}")))?
            }
        };

        if !auth_res.success() {
            return Err(KDataError::Ssh("SSH authentication rejected by server".into()));
        }

        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| KDataError::Ssh(format!("Failed to bind local tunnel port: {e}")))?;
        let local_port = listener
            .local_addr()
            .map_err(|e| KDataError::Ssh(e.to_string()))?
            .port();

        let shutdown = CancellationToken::new();
        let cancel = shutdown.clone();
        let session = Arc::new(session);
        let rhost = remote_host.to_string();

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = cancel.cancelled() => break,
                    accepted = listener.accept() => {
                        let Ok((mut tcp, _)) = accepted else { break };
                        let sess = session.clone();
                        let rh = rhost.clone();
                        tokio::spawn(async move {
                            let Ok(channel) = sess.channel_open_direct_tcpip(&rh, u32::from(remote_port), "127.0.0.1", 0).await else {
                                return;
                            };
                            let mut stream = channel.into_stream();
                            let _ = tokio::io::copy_bidirectional(&mut tcp, &mut stream).await;
                        });
                    }
                }
            }
        });

        Ok(Self {
            local_port,
            shutdown,
        })
    }
}

impl Drop for SshTunnel {
    fn drop(&mut self) {
        self.shutdown.cancel();
    }
}
