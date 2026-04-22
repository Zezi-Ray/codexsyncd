use anyhow::{Context, Result};
use base64::prelude::*;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub fn decode_jwt_payload(token: &str) -> Option<Value> {
    let payload = token.split('.').nth(1)?;
    let bytes = BASE64_URL_SAFE_NO_PAD.decode(payload).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn get_access_token(auth_json: &Value) -> Option<&str> {
    auth_json
        .pointer("/tokens/access_token")
        .and_then(Value::as_str)
        .or_else(|| auth_json.get("accessToken").and_then(Value::as_str))
}

pub fn get_account_id(auth_json: &Value, fallback: Option<&str>) -> Option<String> {
    auth_json
        .pointer("/tokens/account_id")
        .and_then(Value::as_str)
        .or_else(|| auth_json.get("accountId").and_then(Value::as_str))
        .or(fallback)
        .map(ToOwned::to_owned)
}

pub fn get_expires_at_ms(auth_json: &Value) -> i64 {
    get_access_token(auth_json)
        .and_then(decode_jwt_payload)
        .and_then(|payload| {
            payload
                .get("exp")
                .and_then(Value::as_i64)
                .map(|exp| exp * 1000)
        })
        .unwrap_or(0)
}

pub fn read_json(path: &Path) -> Result<Value> {
    let bytes = fs::read(path).with_context(|| format!("failed to read {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("failed to parse {}", path.display()))
}

pub fn write_json(path: &Path, value: &Value) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let bytes = serde_json::to_vec_pretty(value)?;
    let temp_path = temp_path_for(path);
    fs::write(&temp_path, [&bytes[..], b"\n"].concat())
        .with_context(|| format!("failed to write {}", temp_path.display()))?;
    set_mode_0600(&temp_path)?;
    fs::rename(&temp_path, path).with_context(|| {
        format!(
            "failed to atomically replace {} with {}",
            path.display(),
            temp_path.display()
        )
    })?;
    set_mode_0600(path)?;
    Ok(())
}

pub fn atomic_copy_file(source_path: &Path, target_path: &Path) -> Result<()> {
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let temp_path = temp_path_for(target_path);
    fs::copy(source_path, &temp_path).with_context(|| {
        format!(
            "failed to copy {} to {}",
            source_path.display(),
            temp_path.display()
        )
    })?;
    set_mode_0600(&temp_path)?;
    fs::rename(&temp_path, target_path).with_context(|| {
        format!(
            "failed to atomically replace {} with {}",
            target_path.display(),
            temp_path.display()
        )
    })?;
    set_mode_0600(target_path)?;
    Ok(())
}

pub fn backup_file_if_present(target_path: &Path, backup_path: &Path) -> Result<bool> {
    if !target_path.exists() {
        return Ok(false);
    }
    if let Some(parent) = backup_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    fs::copy(target_path, backup_path).with_context(|| {
        format!(
            "failed to back up {} to {}",
            target_path.display(),
            backup_path.display()
        )
    })?;
    set_mode_0600(backup_path)?;
    Ok(true)
}

pub fn get_file_mtime_ms(path: &Path) -> i64 {
    let Ok(metadata) = fs::metadata(path) else {
        return 0;
    };
    let Ok(modified) = metadata.modified() else {
        return 0;
    };
    let Ok(duration) = modified.duration_since(std::time::UNIX_EPOCH) else {
        return 0;
    };
    duration.as_millis().try_into().unwrap_or(i64::MAX)
}

pub fn set_mode_0600(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let permissions = fs::Permissions::from_mode(0o600);
        fs::set_permissions(path, permissions)
            .with_context(|| format!("failed to chmod 0600 {}", path.display()))?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

pub fn temp_path_for(path: &Path) -> PathBuf {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("auth.json");
    path.with_file_name(format!(
        ".{file_name}.codex-auth-syncd.{}.tmp",
        std::process::id()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_jwt_payload_decodes_base64url_payload() {
        let payload = BASE64_URL_SAFE_NO_PAD.encode(r#"{"exp":123,"sub":"acct"}"#);
        let token = format!("header.{payload}.sig");
        let decoded = decode_jwt_payload(&token).unwrap();
        assert_eq!(decoded["exp"], 123);
        assert_eq!(decoded["sub"], "acct");
    }

    #[test]
    fn decode_jwt_payload_returns_none_for_invalid_tokens() {
        assert!(decode_jwt_payload("not-a-jwt").is_none());
        assert!(decode_jwt_payload("a.not-json.c").is_none());
    }
}
