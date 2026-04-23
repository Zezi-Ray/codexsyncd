use crate::auth_json::{
    atomic_copy_file, backup_file_if_present, get_account_id, read_json, write_json,
};
use crate::codexbar::{home_dir, load_codexbar_accounts, CodexBarAccount};
use crate::processes::has_running_codex_process;
use crate::selector::select_best_account;
use crate::usage::{load_usage_map, usage_for_account, UsageSource};
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct SyncOptions {
    pub apply: bool,
    pub allow_while_codex_running: bool,
    pub usage_source: UsageSource,
    pub usage_file: Option<PathBuf>,
    pub accounts_path: Option<PathBuf>,
    pub target_auth_path: Option<PathBuf>,
    pub state_path: Option<PathBuf>,
    pub min_token_ms: i64,
    pub now_ms: Option<i64>,
    pub codex_running_override: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    pub dry_run: bool,
    pub switched: bool,
    pub skipped: bool,
    pub reason: Option<String>,
    pub target_auth_path: PathBuf,
    pub selected: Option<AccountSummary>,
    pub accounts: Vec<AccountSummary>,
    pub usage_source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub email: Option<String>,
    pub account_id: Option<String>,
    pub auth_path: PathBuf,
    pub expires_at: Option<String>,
    pub updated_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<crate::usage::Usage>,
}

pub fn default_target_auth_path() -> PathBuf {
    home_dir().join(".codex/auth.json")
}

pub fn default_state_path() -> PathBuf {
    home_dir().join(".codex/codex-auth-syncd/state.json")
}

pub fn sync_once(options: SyncOptions) -> Result<SyncResult> {
    let now_ms = options.now_ms.unwrap_or_else(current_time_ms);
    let mut accounts = load_codexbar_accounts(options.accounts_path.as_deref(), now_ms)?;
    let usage_map = load_usage_map(
        options.usage_source,
        options.usage_file.as_deref(),
        &accounts,
        now_ms,
        options.min_token_ms,
    )?;
    if options.usage_source == UsageSource::CodexbarOauth {
        accounts = load_codexbar_accounts(options.accounts_path.as_deref(), now_ms)?;
    }
    for account in &mut accounts {
        account.usage = usage_for_account(&usage_map, account);
    }
    let selected = select_best_account(&accounts, &usage_map, now_ms, options.min_token_ms);
    let target_auth_path = options
        .target_auth_path
        .unwrap_or_else(default_target_auth_path);
    let state_path = options.state_path.unwrap_or_else(default_state_path);
    let dry_run = !options.apply;

    let mut result = SyncResult {
        dry_run,
        switched: false,
        skipped: false,
        reason: None,
        target_auth_path: target_auth_path.clone(),
        selected: selected.as_ref().map(summarize_account),
        accounts: accounts.iter().map(summarize_account).collect(),
        usage_source: options.usage_source.to_string(),
        backup_path: None,
    };

    let Some(selected) = selected else {
        result.skipped = true;
        result.reason = Some("no-valid-codexbar-account".to_string());
        maybe_persist_state(&state_path, &result)?;
        return Ok(result);
    };

    let codex_running = match options.codex_running_override {
        Some(value) => value,
        None => has_running_codex_process()?,
    };
    if codex_running && !options.allow_while_codex_running {
        result.skipped = true;
        result.reason = Some("codex-process-running".to_string());
        maybe_persist_state(&state_path, &result)?;
        return Ok(result);
    }

    if dry_run {
        result.skipped = true;
        result.reason = Some("dry-run".to_string());
        maybe_persist_state(&state_path, &result)?;
        return Ok(result);
    }

    let current_account_id = if target_auth_path.exists() {
        read_json(&target_auth_path)
            .ok()
            .and_then(|auth| get_account_id(&auth, None))
    } else {
        None
    };

    if current_account_id.is_some() && current_account_id == selected.account_id {
        result.skipped = true;
        result.reason = Some("already-selected".to_string());
        maybe_persist_state(&state_path, &result)?;
        return Ok(result);
    }

    let backup_path = PathBuf::from(format!(
        "{}.bak.codex-auth-syncd",
        target_auth_path.display()
    ));
    backup_file_if_present(&target_auth_path, &backup_path)?;
    atomic_copy_file(&selected.auth_path, &target_auth_path)?;
    result.switched = true;
    result.reason = Some("switched".to_string());
    result.backup_path = Some(backup_path);
    maybe_persist_state(&state_path, &result)?;
    Ok(result)
}

fn maybe_persist_state(state_path: &Path, result: &SyncResult) -> Result<()> {
    if result.dry_run {
        return Ok(());
    }
    let mut state = serde_json::to_value(result)?;
    if let Value::Object(ref mut object) = state {
        object.insert("updatedAt".to_string(), json!(Utc::now().to_rfc3339()));
    }
    write_json(state_path, &state)
}

pub(crate) fn summarize_account(account: &CodexBarAccount) -> AccountSummary {
    AccountSummary {
        email: account.email.clone(),
        account_id: account.account_id.clone(),
        auth_path: account.auth_path.clone(),
        expires_at: ms_to_iso(account.expires_at),
        updated_at: ms_to_iso(account.updated_at),
        usage: account.usage,
    }
}

fn ms_to_iso(ms: i64) -> Option<String> {
    if ms <= 0 {
        return None;
    }
    DateTime::<Utc>::from_timestamp_millis(ms).map(|dt| dt.to_rfc3339())
}

fn current_time_ms() -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    now.as_millis().try_into().unwrap_or(i64::MAX)
}
