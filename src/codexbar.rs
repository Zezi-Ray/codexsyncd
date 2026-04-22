use crate::auth_json::{get_account_id, get_expires_at_ms, get_file_mtime_ms, read_json};
use anyhow::Result;
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexBarAccount {
    pub email: Option<String>,
    pub id: Option<String>,
    pub account_id: Option<String>,
    pub auth_path: PathBuf,
    pub managed_home_path: PathBuf,
    pub expires_at: i64,
    pub expired: bool,
    pub updated_at: i64,
    pub workspace_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<crate::usage::Usage>,
}

pub fn default_codexbar_accounts_path() -> PathBuf {
    home_dir().join("Library/Application Support/CodexBar/managed-codex-accounts.json")
}

pub fn load_codexbar_accounts(
    accounts_path: Option<&Path>,
    now_ms: i64,
) -> Result<Vec<CodexBarAccount>> {
    let path = accounts_path
        .map(Path::to_path_buf)
        .unwrap_or_else(default_codexbar_accounts_path);
    if !path.exists() {
        return Ok(Vec::new());
    }

    let data = read_json(&path)?;
    let rows = data
        .get("accounts")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut accounts = Vec::new();

    for row in rows {
        let Some(managed_home) = row.get("managedHomePath").and_then(Value::as_str) else {
            continue;
        };
        let managed_home_path = PathBuf::from(managed_home);
        let auth_path = managed_home_path.join("auth.json");
        if !auth_path.exists() {
            continue;
        }

        let Ok(auth_json) = read_json(&auth_path) else {
            continue;
        };
        let fallback = row
            .get("providerAccountID")
            .and_then(Value::as_str)
            .or_else(|| row.get("workspaceAccountID").and_then(Value::as_str));
        let expires_at = get_expires_at_ms(&auth_json);
        let updated_at = seconds_to_ms(
            row.get("updatedAt")
                .and_then(Value::as_f64)
                .or_else(|| row.get("lastAuthenticatedAt").and_then(Value::as_f64))
                .unwrap_or(0.0),
        );
        let updated_at = if updated_at > 0 {
            updated_at
        } else {
            get_file_mtime_ms(&auth_path)
        };

        accounts.push(CodexBarAccount {
            email: row
                .get("email")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned),
            id: row.get("id").and_then(Value::as_str).map(ToOwned::to_owned),
            account_id: get_account_id(&auth_json, fallback),
            auth_path,
            managed_home_path,
            expires_at,
            expired: expires_at <= now_ms,
            updated_at,
            workspace_label: row
                .get("workspaceLabel")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned),
            usage: None,
        });
    }

    Ok(accounts)
}

fn seconds_to_ms(value: f64) -> i64 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    if value < 1e12 {
        (value * 1000.0) as i64
    } else {
        value as i64
    }
}

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}
