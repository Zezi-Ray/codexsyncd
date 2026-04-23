use crate::auth_json::{get_account_id, read_json};
use crate::codexbar::{load_codexbar_accounts, CodexBarAccount};
use crate::launch_agent::default_plist_path;
use crate::selector::select_best_account;
use crate::sync::{
    default_state_path, default_target_auth_path, summarize_account, AccountSummary,
};
use crate::usage::{load_usage_map, usage_for_account, USAGE_SOURCE_NAME};
use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct StatusOptions {
    pub accounts_path: Option<PathBuf>,
    pub target_auth_path: Option<PathBuf>,
    pub min_token_ms: i64,
    pub now_ms: Option<i64>,
    pub plist_path: Option<PathBuf>,
    pub state_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusResult {
    pub target_auth_path: PathBuf,
    pub current_target_account_id: Option<String>,
    pub current: Option<AccountSummary>,
    pub next_apply_at: Option<String>,
    pub selected: Option<AccountSummary>,
    pub accounts: Vec<AccountSummary>,
    pub accounts_count: usize,
    pub valid_candidates_count: usize,
    pub launch_agent_installed: bool,
    pub usage_source: String,
}

pub fn status_once(options: StatusOptions) -> Result<StatusResult> {
    let now_ms = options.now_ms.unwrap_or_else(current_time_ms);
    let mut accounts = load_codexbar_accounts(options.accounts_path.as_deref(), now_ms)?;
    let usage_map = load_usage_map(&accounts, now_ms, options.min_token_ms)?;
    accounts = load_codexbar_accounts(options.accounts_path.as_deref(), now_ms)?;
    for account in &mut accounts {
        account.usage = usage_for_account(&usage_map, account);
    }
    let selected = select_best_account(&accounts, &usage_map, now_ms, options.min_token_ms);
    let target_auth_path = options
        .target_auth_path
        .unwrap_or_else(default_target_auth_path);
    let current_target_account_id = read_json(&target_auth_path)
        .ok()
        .and_then(|auth| get_account_id(&auth, None));
    let current = current_target_account_id
        .as_deref()
        .and_then(|account_id| find_account_by_id(&accounts, account_id))
        .map(summarize_account);
    let plist_path = options.plist_path.unwrap_or_else(default_plist_path);
    let state_path = options.state_path.unwrap_or_else(default_state_path);
    let launch_agent_installed = plist_path.exists();
    let next_apply_at = if launch_agent_installed {
        next_apply_at(&plist_path, &state_path)
    } else {
        None
    };

    Ok(StatusResult {
        target_auth_path,
        current_target_account_id,
        current,
        next_apply_at,
        selected: selected.as_ref().map(summarize_account),
        accounts: accounts.iter().map(summarize_account).collect(),
        accounts_count: accounts.len(),
        valid_candidates_count: valid_candidates_count(&accounts, now_ms, options.min_token_ms),
        launch_agent_installed,
        usage_source: USAGE_SOURCE_NAME.to_string(),
    })
}

fn find_account_by_id<'a>(
    accounts: &'a [CodexBarAccount],
    account_id: &str,
) -> Option<&'a CodexBarAccount> {
    accounts.iter().find(|account| {
        account
            .account_id
            .as_deref()
            .is_some_and(|id| id.eq_ignore_ascii_case(account_id))
    })
}

fn next_apply_at(plist_path: &std::path::Path, state_path: &std::path::Path) -> Option<String> {
    let interval_seconds = read_start_interval_seconds(plist_path)?;
    let last_apply_at = read_last_apply_at(state_path)?;
    last_apply_at
        .checked_add_signed(Duration::seconds(interval_seconds.try_into().ok()?))
        .map(|time| time.to_rfc3339())
}

fn read_start_interval_seconds(plist_path: &std::path::Path) -> Option<u64> {
    let contents = fs::read_to_string(plist_path).ok()?;
    let start = contents.find("<key>StartInterval</key>")?;
    let rest = &contents[start..];
    let integer_start = rest.find("<integer>")? + "<integer>".len();
    let integer_rest = &rest[integer_start..];
    let integer_end = integer_rest.find("</integer>")?;
    integer_rest[..integer_end].trim().parse().ok()
}

fn read_last_apply_at(state_path: &std::path::Path) -> Option<DateTime<Utc>> {
    let state = crate::auth_json::read_json(state_path).ok()?;
    state
        .get("updatedAt")
        .and_then(Value::as_str)
        .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
        .map(|time| time.with_timezone(&Utc))
}

fn valid_candidates_count(accounts: &[CodexBarAccount], now_ms: i64, min_token_ms: i64) -> usize {
    accounts
        .iter()
        .filter(|account| account.expires_at > 0 && account.expires_at - now_ms > min_token_ms)
        .count()
}

fn current_time_ms() -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    now.as_millis().try_into().unwrap_or(i64::MAX)
}
