use crate::auth_json::{get_access_token, get_expires_at_ms, read_json, write_json};
use crate::codexbar::CodexBarAccount;
use anyhow::{Context, Result};
use reqwest::blocking::Client;
use reqwest::{header, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

const CODEXBAR_OAUTH_CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
const DEFAULT_USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
const DEFAULT_TOKEN_URL: &str = "https://auth.openai.com/oauth/token";
pub const USAGE_SOURCE_NAME: &str = "codexbar-oauth";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub remaining5h: Option<f64>,
    pub remaining7d: Option<f64>,
}

pub type UsageMap = HashMap<String, Usage>;

#[derive(Debug, Clone)]
pub struct UsageEndpoints {
    pub usage_url: String,
    pub token_url: String,
}

impl Default for UsageEndpoints {
    fn default() -> Self {
        Self {
            usage_url: std::env::var("CODEX_AUTH_SYNCD_USAGE_URL")
                .unwrap_or_else(|_| DEFAULT_USAGE_URL.to_string()),
            token_url: std::env::var("CODEX_AUTH_SYNCD_TOKEN_URL")
                .unwrap_or_else(|_| DEFAULT_TOKEN_URL.to_string()),
        }
    }
}

pub fn load_usage_map(
    accounts: &[CodexBarAccount],
    now_ms: i64,
    min_token_ms: i64,
) -> Result<UsageMap> {
    if let Ok(fixture) = std::env::var("CODEX_AUTH_SYNCD_USAGE_FIXTURE_JSON") {
        return load_usage_fixture_map(&fixture);
    }
    load_codexbar_oauth_usage_map(accounts, now_ms, min_token_ms)
}

fn load_usage_fixture_map(fixture: &str) -> Result<UsageMap> {
    let data: Value =
        serde_json::from_str(fixture).context("failed to parse usage fixture JSON")?;
    let rows = data
        .get("accounts")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut map = HashMap::new();

    for (key, value) in rows {
        let Some(row) = value.as_object() else {
            continue;
        };
        map.insert(
            key.to_lowercase(),
            Usage {
                remaining5h: normalize_percent(row.get("remaining5h")),
                remaining7d: normalize_percent(row.get("remaining7d")),
            },
        );
    }

    Ok(map)
}

pub fn load_codexbar_oauth_usage_map(
    accounts: &[CodexBarAccount],
    now_ms: i64,
    min_token_ms: i64,
) -> Result<UsageMap> {
    let client = Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .context("failed to build usage HTTP client")?;
    let endpoints = UsageEndpoints::default();
    let mut map = HashMap::new();

    for account in accounts {
        let Ok(Some(usage)) =
            load_account_oauth_usage(account, now_ms, min_token_ms, &client, &endpoints)
        else {
            continue;
        };
        insert_account_usage(&mut map, account, usage);
    }

    Ok(map)
}

fn load_account_oauth_usage(
    account: &CodexBarAccount,
    now_ms: i64,
    min_token_ms: i64,
    client: &Client,
    endpoints: &UsageEndpoints,
) -> Result<Option<Usage>> {
    let mut auth_json = read_json(&account.auth_path)?;
    let mut access_token = match get_access_token(&auth_json) {
        Some(token) if !token.is_empty() => token.to_string(),
        _ => return Ok(None),
    };

    if get_expires_at_ms(&auth_json) - now_ms <= min_token_ms {
        let Some(refreshed) =
            refresh_account_tokens(&account.auth_path, &auth_json, client, endpoints)?
        else {
            return Ok(None);
        };
        auth_json = refreshed;
        access_token = match get_access_token(&auth_json) {
            Some(token) if !token.is_empty() => token.to_string(),
            _ => return Ok(None),
        };
    }

    match fetch_wham_usage(client, &endpoints.usage_url, &access_token)? {
        UsageFetch::Usage(usage) => Ok(Some(usage)),
        UsageFetch::TokenExpired => {
            let Some(refreshed) =
                refresh_account_tokens(&account.auth_path, &auth_json, client, endpoints)?
            else {
                return Ok(None);
            };
            let Some(token) = get_access_token(&refreshed) else {
                return Ok(None);
            };
            match fetch_wham_usage(client, &endpoints.usage_url, token)? {
                UsageFetch::Usage(usage) => Ok(Some(usage)),
                UsageFetch::TokenExpired => Ok(None),
            }
        }
    }
}

enum UsageFetch {
    Usage(Usage),
    TokenExpired,
}

fn fetch_wham_usage(client: &Client, usage_url: &str, access_token: &str) -> Result<UsageFetch> {
    let response = client
        .get(usage_url)
        .bearer_auth(access_token)
        .header(header::ACCEPT, "application/json")
        .send()
        .context("failed to request WHAM usage")?;
    let status = response.status();
    let text = response
        .text()
        .context("failed to read WHAM usage response")?;

    if status == StatusCode::UNAUTHORIZED && text.contains("token_expired") {
        return Ok(UsageFetch::TokenExpired);
    }
    if !status.is_success() {
        anyhow::bail!("WHAM usage request failed with status {status}");
    }

    let value: Value = serde_json::from_str(&text).context("failed to parse WHAM usage JSON")?;
    Ok(UsageFetch::Usage(usage_from_wham_json(&value)?))
}

fn refresh_account_tokens(
    auth_path: &Path,
    auth_json: &Value,
    client: &Client,
    endpoints: &UsageEndpoints,
) -> Result<Option<Value>> {
    let Some(refresh_token) = auth_json
        .pointer("/tokens/refresh_token")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
    else {
        return Ok(None);
    };

    let body = serde_urlencoded::to_string([
        ("grant_type", "refresh_token"),
        ("client_id", CODEXBAR_OAUTH_CLIENT_ID),
        ("refresh_token", refresh_token),
    ])?;
    let response = client
        .post(&endpoints.token_url)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::ACCEPT, "application/json")
        .body(body)
        .send()
        .context("failed to refresh CodexBar OAuth token")?;

    if !response.status().is_success() {
        return Ok(None);
    }

    let refresh_response: Value = response
        .json()
        .context("failed to parse CodexBar OAuth refresh response")?;
    let mut updated = auth_json.clone();
    let tokens = ensure_tokens_object(&mut updated);

    copy_string_field(&refresh_response, tokens, "access_token");
    copy_string_field(&refresh_response, tokens, "id_token");
    copy_string_field(&refresh_response, tokens, "refresh_token");
    write_json(auth_path, &updated)?;
    Ok(Some(updated))
}

fn ensure_tokens_object(auth_json: &mut Value) -> &mut Map<String, Value> {
    if !auth_json.is_object() {
        *auth_json = Value::Object(Map::new());
    }
    let object = auth_json.as_object_mut().expect("auth_json object ensured");
    object
        .entry("tokens")
        .or_insert_with(|| Value::Object(Map::new()));
    if !object["tokens"].is_object() {
        object.insert("tokens".to_string(), Value::Object(Map::new()));
    }
    object["tokens"]
        .as_object_mut()
        .expect("tokens object ensured")
}

fn copy_string_field(source: &Value, target: &mut Map<String, Value>, key: &str) {
    if let Some(value) = source.get(key).and_then(Value::as_str) {
        target.insert(key.to_string(), Value::String(value.to_string()));
    }
}

pub fn usage_from_wham_json(value: &Value) -> Result<Usage> {
    let primary = value.pointer("/rate_limit/primary_window");
    if primary.is_none() {
        anyhow::bail!("WHAM usage JSON missing primary_window used_percent");
    }
    let secondary = value.pointer("/rate_limit/secondary_window");
    let mut usage = Usage {
        remaining5h: None,
        remaining7d: None,
    };

    apply_window_usage(&mut usage, primary, WindowFallback::Primary);
    apply_window_usage(&mut usage, secondary, WindowFallback::Secondary);
    Ok(usage)
}

fn used_percent_to_remaining(value: Option<&Value>) -> Option<f64> {
    normalize_percent(value).map(|used| (100.0 - used).clamp(0.0, 100.0))
}

enum WindowFallback {
    Primary,
    Secondary,
}

fn apply_window_usage(usage: &mut Usage, window: Option<&Value>, fallback: WindowFallback) {
    let Some(window) = window.and_then(Value::as_object) else {
        return;
    };
    let remaining = used_percent_to_remaining(window.get("used_percent"));
    let window_seconds = window.get("limit_window_seconds").and_then(Value::as_i64);

    match window_seconds {
        Some(18_000) => usage.remaining5h = remaining,
        Some(604_800) => usage.remaining7d = remaining,
        _ => match fallback {
            WindowFallback::Primary => usage.remaining5h = remaining,
            WindowFallback::Secondary => usage.remaining7d = remaining,
        },
    }
}

fn insert_account_usage(map: &mut UsageMap, account: &CodexBarAccount, usage: Usage) {
    if let Some(email) = account.email.as_deref() {
        map.insert(email.to_lowercase(), usage);
    }
    if let Some(account_id) = account.account_id.as_deref() {
        map.insert(account_id.to_lowercase(), usage);
    }
}

pub fn usage_for_account(usage_map: &UsageMap, account: &CodexBarAccount) -> Option<Usage> {
    if usage_map.is_empty() {
        return None;
    }

    account
        .email
        .as_ref()
        .and_then(|email| usage_map.get(&email.to_lowercase()).copied())
        .or_else(|| {
            account
                .account_id
                .as_ref()
                .and_then(|id| usage_map.get(&id.to_lowercase()).copied())
        })
}

fn normalize_percent(value: Option<&Value>) -> Option<f64> {
    let number = match value? {
        Value::Null => return None,
        Value::String(text) if text.is_empty() => return None,
        Value::String(text) => text.trim_end_matches('%').parse::<f64>().ok()?,
        other => other.as_f64()?,
    };

    if !number.is_finite() {
        return None;
    }
    Some(number.clamp(0.0, 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn uses_codexbar_oauth_client_id() {
        assert_eq!(CODEXBAR_OAUTH_CLIENT_ID, "app_EMoamEEZ73f0CkXaXp7hrann");
    }

    #[test]
    fn maps_wham_usage_json_to_remaining_windows() {
        let usage = usage_from_wham_json(&json!({
            "rate_limit": {
                "primary_window": {
                    "used_percent": 37.5
                },
                "secondary_window": {
                    "used_percent": 12
                }
            }
        }))
        .unwrap();

        assert_eq!(usage.remaining5h, Some(62.5));
        assert_eq!(usage.remaining7d, Some(88.0));
    }

    #[test]
    fn maps_missing_secondary_window_to_none() {
        let usage = usage_from_wham_json(&json!({
            "rate_limit": {
                "primary_window": {
                    "used_percent": 20
                }
            }
        }))
        .unwrap();

        assert_eq!(usage.remaining5h, Some(80.0));
        assert_eq!(usage.remaining7d, None);
    }

    #[test]
    fn maps_free_primary_week_window_to_7d_remaining() {
        let usage = usage_from_wham_json(&json!({
            "plan_type": "free",
            "rate_limit": {
                "primary_window": {
                    "limit_window_seconds": 604800,
                    "used_percent": 25
                },
                "secondary_window": null
            }
        }))
        .unwrap();

        assert_eq!(usage.remaining5h, None);
        assert_eq!(usage.remaining7d, Some(75.0));
    }
}
