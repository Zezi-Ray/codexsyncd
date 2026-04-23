use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::json;
use std::fs;
use tempfile::TempDir;

#[test]
fn help_prints_usage_without_side_effects() {
    let temp = TempDir::new().unwrap();
    let plist_path = temp.path().join("agent.plist");

    cmd()
        .args([
            "install-agent",
            "--help",
            "--plist",
            plist_path.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Usage:"))
        .stdout(predicate::str::contains("install-agent"))
        .stderr(predicate::str::is_empty());

    assert!(!plist_path.exists());
}

#[test]
fn dry_run_selects_best_usage_account_without_writing_target_or_state() {
    let fixture = Fixture::new();
    let accounts = fixture.accounts_path();
    let target = fixture.root.path().join("target-auth.json");
    let state = fixture.root.path().join("state.json");
    let usage = fixture.root.path().join("usage.json");

    fixture.add_account("old@example.test", "acct-old", 1, 4_102_444_800);
    fixture.add_account("best@example.test", "acct-best", 2, 4_102_444_800);
    fs::write(
        &usage,
        serde_json::to_vec_pretty(&json!({
            "accounts": {
                "old@example.test": { "remaining5h": 90, "remaining7d": 90 },
                "best@example.test": { "remaining5h": 99, "remaining7d": 10 }
            }
        }))
        .unwrap(),
    )
    .unwrap();
    fixture.write_accounts();

    let output = cmd()
        .args([
            "sync",
            "--dry-run",
            "--json",
            "--allow-while-codex-running",
            "--accounts",
            accounts.to_str().unwrap(),
            "--target",
            target.to_str().unwrap(),
            "--state",
            state.to_str().unwrap(),
            "--usage-file",
            usage.to_str().unwrap(),
            "--codex-running",
            "false",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"reason\": \"dry-run\""))
        .stdout(predicate::str::contains("best@example.test"))
        .get_output()
        .stdout
        .clone();

    let result: serde_json::Value = serde_json::from_slice(&output).unwrap();
    let best = result["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|account| account["email"] == "best@example.test")
        .unwrap();
    assert_eq!(best["usage"]["remaining5h"], 99.0);
    assert_eq!(best["usage"]["remaining7d"], 10.0);

    assert!(!target.exists());
    assert!(!state.exists());
}

#[test]
fn apply_backs_up_replaces_target_sets_0600_and_writes_state() {
    let fixture = Fixture::new();
    let accounts = fixture.accounts_path();
    let target = fixture.root.path().join("target-auth.json");
    let state = fixture.root.path().join("state.json");

    fixture.add_account("fresh@example.test", "acct-fresh", 9, 4_102_444_800);
    fixture.write_accounts();
    fs::write(&target, auth_json("acct-current", 4_102_444_800)).unwrap();

    cmd()
        .args([
            "sync",
            "--apply",
            "--json",
            "--allow-while-codex-running",
            "--accounts",
            accounts.to_str().unwrap(),
            "--target",
            target.to_str().unwrap(),
            "--state",
            state.to_str().unwrap(),
            "--codex-running",
            "false",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"reason\": \"switched\""));

    let target_json: serde_json::Value =
        serde_json::from_slice(&fs::read(&target).unwrap()).unwrap();
    assert_eq!(target_json["tokens"]["account_id"], "acct-fresh");
    assert!(target
        .with_file_name("target-auth.json.bak.codex-auth-syncd")
        .exists());
    assert!(state.exists());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&target).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}

#[test]
fn expired_and_soon_expiring_tokens_are_skipped() {
    let fixture = Fixture::new();
    let target = fixture.root.path().join("target-auth.json");
    let state = fixture.root.path().join("state.json");

    fixture.add_account("soon@example.test", "acct-soon", 1, 1_776_816_060);
    fixture.add_account("later@example.test", "acct-later", 2, 4_102_444_800);
    fixture.write_accounts();

    cmd()
        .args([
            "sync",
            "--dry-run",
            "--json",
            "--allow-while-codex-running",
            "--accounts",
            fixture.accounts_path().to_str().unwrap(),
            "--target",
            target.to_str().unwrap(),
            "--state",
            state.to_str().unwrap(),
            "--min-token-minutes",
            "15",
            "--now-ms",
            "1776816000000",
            "--codex-running",
            "false",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("later@example.test"))
        .stdout(predicate::str::contains("\"reason\": \"dry-run\""));
}

#[test]
fn install_agent_writes_release_binary_program_arguments() {
    let temp = TempDir::new().unwrap();
    let plist = temp.path().join("com.ray.codex-auth-syncd.plist");
    let log_dir = temp.path().join("logs");

    cmd()
        .args([
            "install-agent",
            "--interval",
            "42",
            "--plist",
            plist.to_str().unwrap(),
            "--log-dir",
            log_dir.to_str().unwrap(),
            "--skip-launchctl",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Installed LaunchAgent"));

    let contents = fs::read_to_string(plist).unwrap();
    assert!(contents.contains("<string>sync</string>"));
    assert!(contents.contains("<string>--apply</string>"));
    assert!(contents.contains("<string>--usage-source</string>"));
    assert!(contents.contains("<string>codexbar-oauth</string>"));
    assert!(contents.contains("<integer>42</integer>"));
    assert!(contents.contains("stdout.log"));
    assert!(contents.contains("stderr.log"));
}

#[test]
fn status_json_reports_read_only_state() {
    let fixture = Fixture::new();
    let accounts = fixture.accounts_path();
    let target = fixture.root.path().join("target-auth.json");
    let usage = fixture.root.path().join("usage.json");
    let plist = fixture.root.path().join("com.ray.codex-auth-syncd.plist");
    let backup = target.with_file_name("target-auth.json.bak.codex-auth-syncd");

    fixture.add_account("old@example.test", "acct-old", 1, 4_102_444_800);
    fixture.add_account("best@example.test", "acct-best", 2, 4_102_444_800);
    fixture.add_account("soon@example.test", "acct-soon", 3, 1_776_816_060);
    fixture.write_accounts();
    fs::write(&target, auth_json("acct-current", 4_102_444_800)).unwrap();
    let before_target = fs::read(&target).unwrap();
    fs::write(&plist, "plist marker").unwrap();
    fs::write(
        &usage,
        serde_json::to_vec_pretty(&json!({
            "accounts": {
                "old@example.test": { "remaining5h": 80, "remaining7d": 99 },
                "best@example.test": { "remaining5h": 99, "remaining7d": 1 }
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let output = cmd()
        .args([
            "status",
            "--json",
            "--accounts",
            accounts.to_str().unwrap(),
            "--target",
            target.to_str().unwrap(),
            "--usage-file",
            usage.to_str().unwrap(),
            "--usage-source",
            "file",
            "--min-token-minutes",
            "15",
            "--now-ms",
            "1776816000000",
            "--plist",
            plist.to_str().unwrap(),
            "--codex-running",
            "false",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let status: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(
        status["targetAuthPath"].as_str(),
        Some(target.to_string_lossy().as_ref())
    );
    assert_eq!(status["currentTargetAccountId"], "acct-current");
    assert_eq!(status["selected"]["email"], "best@example.test");
    assert_eq!(status["selected"]["usage"]["remaining5h"], 99.0);
    assert_eq!(status["selected"]["usage"]["remaining7d"], 1.0);
    assert_eq!(status["accountsCount"], 3);
    assert_eq!(status["validCandidatesCount"], 2);
    assert!(status["codexRunning"].is_boolean());
    assert_eq!(status["launchAgentInstalled"], true);
    assert_eq!(status["usageSource"], "file");
    assert_eq!(fs::read(&target).unwrap(), before_target);
    assert!(!backup.exists());
}

#[test]
fn status_help_prints_usage_without_side_effects() {
    let temp = TempDir::new().unwrap();
    let plist = temp.path().join("com.ray.codex-auth-syncd.plist");

    cmd()
        .args(["status", "--help", "--plist", plist.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("Usage:"))
        .stdout(predicate::str::contains("status"))
        .stderr(predicate::str::is_empty());

    assert!(!plist.exists());
}

fn cmd() -> Command {
    Command::cargo_bin("codex-auth-syncd").unwrap()
}

struct Fixture {
    root: TempDir,
    accounts: std::cell::RefCell<Vec<serde_json::Value>>,
}

impl Fixture {
    fn new() -> Self {
        Self {
            root: TempDir::new().unwrap(),
            accounts: std::cell::RefCell::new(Vec::new()),
        }
    }

    fn accounts_path(&self) -> std::path::PathBuf {
        self.root.path().join("managed-codex-accounts.json")
    }

    fn add_account(&self, email: &str, account_id: &str, updated_at: i64, exp: i64) {
        let managed_home = self.root.path().join(account_id);
        fs::create_dir_all(&managed_home).unwrap();
        fs::write(managed_home.join("auth.json"), auth_json(account_id, exp)).unwrap();
        self.accounts.borrow_mut().push(json!({
            "email": email,
            "providerAccountID": account_id,
            "managedHomePath": managed_home,
            "updatedAt": updated_at
        }));
    }

    fn write_accounts(&self) {
        fs::write(
            self.accounts_path(),
            serde_json::to_vec_pretty(&json!({ "accounts": self.accounts.borrow().clone() }))
                .unwrap(),
        )
        .unwrap();
    }
}

fn auth_json(account_id: &str, exp: i64) -> Vec<u8> {
    serde_json::to_vec_pretty(&json!({
        "tokens": {
            "account_id": account_id,
            "access_token": fake_jwt(exp),
            "refresh_token": "test-refresh-token"
        }
    }))
    .unwrap()
}

fn fake_jwt(exp: i64) -> String {
    use base64::prelude::*;

    let payload = BASE64_URL_SAFE_NO_PAD.encode(format!(r#"{{"exp":{exp}}}"#));
    format!("header.{payload}.sig")
}
