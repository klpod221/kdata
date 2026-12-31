// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs;
use std::path::{Path, PathBuf};

use klpod221_vault::VaultFile;
use klpod221_vault::keychain;
use uuid::Uuid;

use crate::error::{KDataError, Result};
use crate::models::ConnectionSecret;

pub const KEYCHAIN_SERVICE: &str = "com.klpod221.kdata";
pub const KEYCHAIN_ACCOUNT: &str = "master-key";

/// Encrypted credential vault storing database passwords via `klpod221-vault`.
pub struct CredentialVault {
    vault_path: PathBuf,
    master_password: String,
    inner: VaultFile,
}

impl CredentialVault {
    pub fn open(data_dir: &Path) -> Result<Self> {
        fs::create_dir_all(data_dir)?;
        let key_path = data_dir.join(".vault.key");
        let vault_path = data_dir.join("credentials.vault.json");
        let master_password = load_or_create_master_password(&key_path, &vault_path);
        Self::open_with_password(vault_path, master_password)
    }

    pub fn open_with_password(vault_path: PathBuf, master_password: String) -> Result<Self> {
        let inner = if vault_path.exists() {
            let raw = fs::read_to_string(&vault_path)?;
            VaultFile::from_encrypted_json(&raw, &master_password)
                .map_err(|e| KDataError::Vault(e.to_string()))?
        } else {
            VaultFile::new()
        };
        Ok(Self {
            vault_path,
            master_password,
            inner,
        })
    }

    fn persist(&self) -> Result<()> {
        if let Some(parent) = self.vault_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = self
            .inner
            .to_encrypted_json(&self.master_password)
            .map_err(|e| KDataError::Vault(e.to_string()))?;
        fs::write(&self.vault_path, json)?;
        Ok(())
    }

    pub fn save_secret(&mut self, connection_id: &str, secret: &ConnectionSecret) -> Result<()> {
        let serialized =
            serde_json::to_string(secret).map_err(|e| KDataError::Vault(e.to_string()))?;
        self.inner.set(connection_id, &serialized);
        self.persist()
    }

    pub fn load_secret(&self, connection_id: &str) -> ConnectionSecret {
        self.inner
            .get(connection_id)
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default()
    }

    pub fn delete_secret(&mut self, connection_id: &str) -> Result<()> {
        if self.inner.remove(connection_id).is_some() {
            self.persist()?;
        }
        Ok(())
    }
}

fn read_key_file(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn write_key_file(path: &Path, key: &str) {
    let _ = fs::write(path, key);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
}

fn load_or_create_master_password(key_path: &Path, vault_path: &Path) -> String {
    let kc = keychain::load_secret(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
        .ok()
        .flatten()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let file = read_key_file(key_path);

    if let Some(ref k) = kc
        && (!vault_path.exists()
            || CredentialVault::open_with_password(vault_path.to_path_buf(), k.clone()).is_ok())
    {
        return k.clone();
    }
    if let Some(ref f) = file
        && (!vault_path.exists()
            || CredentialVault::open_with_password(vault_path.to_path_buf(), f.clone()).is_ok())
    {
        let _ = keychain::store_secret(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT, f);
        return f.clone();
    }
    if let Some(k) = kc {
        return k;
    }
    if let Some(f) = file {
        return f;
    }

    let generated = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let _ = keychain::store_secret(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT, &generated);
    write_key_file(key_path, &generated);
    generated
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_save_load_delete_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.vault.json");
        let mut vault =
            CredentialVault::open_with_password(path.clone(), "secret-pass".into()).unwrap();
        vault
            .save_secret(
                "conn-1",
                &ConnectionSecret {
                    password: "db-password".into(),
                    ..ConnectionSecret::default()
                },
            )
            .unwrap();

        let reopened = CredentialVault::open_with_password(path, "secret-pass".into()).unwrap();
        assert_eq!(reopened.load_secret("conn-1").password, "db-password");

        let mut mutable = reopened;
        mutable.delete_secret("conn-1").unwrap();
        assert_eq!(mutable.load_secret("conn-1").password, "");
    }
}
