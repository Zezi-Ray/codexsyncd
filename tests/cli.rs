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
        .args(["install", "--help", "--plist", plist_path.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Usage: codexsyncd install [OPTIONS]",
        ))
        .stdout(predicate::str::contains("install"))
        .stderr(predicate::str::is_empty());

    assert!(!plist_path.exists());
}

#[test]
fn dry_run_selects_best_usage_account_without_writing_target_or_state() {
    let fixture = Fixture::new();
    let accounts = fixture.accounts_path();
    let target = fixture.root.path().join("target-auth.json");
    let state = fixture.root.path().join("state.json");
    let usage = usage_fixture(&[
        ("old@example.test", 90.0, Some(90.0)),
        ("best@example.test", 99.0, Some(10.0)),
    ]);

    fixture.add_account("old@example.test", "acct-old", 1, 4_102_444_800);
    fixture.add_account("best@example.test", "acct-best", 2, 4_102_444_800);
    fixture.write_accounts();

    let output = cmd()
        .env("CODEX_AUTH_SYNCD_USAGE_FIXTURE_JSON", usage)
        .args([
            "sync",
            "--dry-run",
            "--json",
            "--accounts",
            accounts.to_str().unwrap(),
            "--target",
            target.to_str().unwrap(),
            "--state",
            state.to_str().unwrap(),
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
    let usage = usage_fixture(&[("fresh@example.test", 100.0, Some(100.0))]);

    fixture.add_account("fresh@example.test", "acct-fresh", 9, 4_102_444_800);
    fixture.write_accounts();
    fs::write(&target, auth_json("acct-current", 4_102_444_800)).unwrap();

    cmd()
        .env("CODEX_AUTH_SYNCD_USAGE_FIXTURE_JSON", usage)
        .args([
            "sync",
            "--apply",
            "--json",
            "--accounts",
            accounts.to_str().unwrap(),
            "--target",
            target.to_str().unwrap(),
            "--state",
            state.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"reason\": \"switched\""));

    let target_json: serde_json::Value =
        serde_json::from_slice(&fs::read(&target).unwrap()).unwrap();
    assert_eq!(target_json["tokens"]["account_id"], "acct-fresh");
    assert!(target
        .with_file_name("target-auth.json.bak.codexsyncd")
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
    let usage = usage_fixture(&[("later@example.test", 100.0, Some(100.0))]);

    fixture.add_account("soon@example.test", "acct-soon", 1, 1_776_816_060);
    fixture.add_account("later@example.test", "acct-later", 2, 4_102_444_800);
    fixture.write_accounts();

    cmd()
        .env("CODEX_AUTH_SYNCD_USAGE_FIXTURE_JSON", usage)
        .args([
            "sync",
            "--dry-run",
            "--json",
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
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("later@example.test"))
        .stdout(predicate::str::contains("\"reason\": \"dry-run\""));
}

#[test]
fn install_writes_release_binary_program_arguments() {
    let temp = TempDir::new().unwrap();
    let plist = temp.path().join("com.ray.codexsyncd.plist");
    let log_dir = temp.path().join("logs");

    cmd()
        .args([
            "install",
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
    assert!(!contents.contains("--usage-source"));
    assert!(contents.contains("<integer>42</integer>"));
    assert!(contents.contains("stdout.log"));
    assert!(contents.contains("stderr.log"));
}

#[test]
fn root_help_shows_short_install_commands() {
    cmd()
        .args(["--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Usage: codexsyncd [COMMAND]"))
        .stdout(predicate::str::contains("install"))
        .stdout(predicate::str::contains("uninstall"))
        .stdout(predicate::str::contains("install-agent").not())
        .stdout(predicate::str::contains("uninstall-agent").not());
}

#[test]
fn status_json_reports_read_only_state() {
    let fixture = Fixture::new();
    let accounts = fixture.accounts_path();
    let target = fixture.root.path().join("target-auth.json");
    let plist = fixture.root.path().join("com.ray.codexsyncd.plist");
    let state = fixture.root.path().join("state.json");
    let backup = target.with_file_name("target-auth.json.bak.codexsyncd");
    let usage = usage_fixture(&[
        ("old@example.test", 80.0, Some(99.0)),
        ("best@example.test", 99.0, Some(1.0)),
        ("soon@example.test", 100.0, Some(100.0)),
    ]);

    fixture.add_account("old@example.test", "acct-old", 1, 4_102_444_800);
    fixture.add_account("best@example.test", "acct-best", 2, 4_102_444_800);
    fixture.add_account("soon@example.test", "acct-soon", 3, 1_776_816_060);
    fixture.write_accounts();
    fs::write(&target, auth_json("acct-old", 4_102_444_800)).unwrap();
    let before_target = fs::read(&target).unwrap();
    write_test_plist(&plist, 1800);
    fs::write(
        &state,
        json!({
            "updatedAt": "2026-04-23T10:00:00+00:00"
        })
        .to_string(),
    )
    .unwrap();

    let output = cmd()
        .env("CODEX_AUTH_SYNCD_USAGE_FIXTURE_JSON", usage)
        .args([
            "status",
            "--json",
            "--accounts",
            accounts.to_str().unwrap(),
            "--target",
            target.to_str().unwrap(),
            "--min-token-minutes",
            "15",
            "--now-ms",
            "1776816000000",
            "--plist",
            plist.to_str().unwrap(),
            "--state",
            state.to_str().unwrap(),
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
    assert_eq!(status["currentTargetAccountId"], "acct-old");
    assert_eq!(status["current"]["email"], "old@example.test");
    assert_eq!(status["current"]["accountId"], "acct-old");
    assert_eq!(status["nextApplyAt"], "2026-04-23T10:30:00+00:00");
    assert_eq!(status["selected"]["email"], "best@example.test");
    assert_eq!(status["selected"]["usage"]["remaining5h"], 99.0);
    assert_eq!(status["selected"]["usage"]["remaining7d"], 1.0);
    assert_eq!(status["accountsCount"], 3);
    assert_eq!(status["validCandidatesCount"], 2);
    assert!(status.get("codexRunning").is_none());
    assert_eq!(status["launchAgentInstalled"], true);
    assert_eq!(status["usageSource"], "codexbar-oauth");
    assert_eq!(fs::read(&target).unwrap(), before_target);
    assert!(!backup.exists());
}

#[test]
fn status_text_reports_selected_and_account_usages() {
    let fixture = Fixture::new();
    let accounts = fixture.accounts_path();
    let target = fixture.root.path().join("target-auth.json");
    let plist = fixture.root.path().join("com.ray.codexsyncd.plist");
    let state = fixture.root.path().join("state.json");
    let usage = usage_fixture(&[
        ("old@example.test", 80.0, Some(99.0)),
        ("best@example.test", 99.0, Some(1.0)),
    ]);

    fixture.add_account("old@example.test", "acct-old", 1, 4_102_444_800);
    fixture.add_account("best@example.test", "acct-best", 2, 4_102_444_800);
    fixture.write_accounts();
    fs::write(&target, auth_json("acct-old", 4_102_444_800)).unwrap();
    write_test_plist(&plist, 1800);
    fs::write(
        &state,
        json!({
            "updatedAt": "2026-04-23T10:00:00+00:00"
        })
        .to_string(),
    )
    .unwrap();

    cmd()
        .env("CODEX_AUTH_SYNCD_USAGE_FIXTURE_JSON", usage)
        .args([
            "status",
            "--accounts",
            accounts.to_str().unwrap(),
            "--target",
            target.to_str().unwrap(),
            "--plist",
            plist.to_str().unwrap(),
            "--state",
            state.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("currentTargetAccountId").not())
        .stdout(predicate::str::contains("current: old@example.test"))
        .stdout(predicate::str::contains("current: old@example.test (ct-old)").not())
        .stdout(predicate::str::contains("nextApplyAt: 2026-04-23 "))
        .stdout(predicate::str::contains("nextApplyAt: 2026-04-23T").not())
        .stdout(predicate::str::contains(
            "selected: best@example.test (t-best)",
        ))
        .stdout(predicate::str::contains("selectedUsage: 5h=99 7d=1"))
        .stdout(predicate::str::contains("accountUsages:"))
        .stdout(predicate::str::contains(
            "old@example.test (ct-old): 5h=80 7d=99",
        ))
        .stdout(predicate::str::contains(
            "best@example.test (t-best): 5h=99 7d=1",
        ));
}

#[test]
fn status_text_omits_5h_when_only_weekly_usage_exists() {
    let fixture = Fixture::new();
    let accounts = fixture.accounts_path();
    let target = fixture.root.path().join("target-auth.json");
    let usage = json!({
        "accounts": {
            "free@example.test": {
                "remaining5h": null,
                "remaining7d": 75.0
            }
        }
    })
    .to_string();

    fixture.add_account("free@example.test", "acct-free", 1, 4_102_444_800);
    fixture.write_accounts();
    fs::write(&target, auth_json("acct-current", 4_102_444_800)).unwrap();

    cmd()
        .env("CODEX_AUTH_SYNCD_USAGE_FIXTURE_JSON", usage)
        .args([
            "status",
            "--accounts",
            accounts.to_str().unwrap(),
            "--target",
            target.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("selectedUsage: 7d=75"))
        .stdout(predicate::str::contains(
            "free@example.test (t-free): 7d=75",
        ))
        .stdout(predicate::str::contains("5h=unknown 7d=75").not());
}

#[test]
fn status_help_prints_usage_without_side_effects() {
    let temp = TempDir::new().unwrap();
    let plist = temp.path().join("com.ray.codexsyncd.plist");

    cmd()
        .args(["status", "--help", "--plist", plist.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Usage: codexsyncd status [OPTIONS]",
        ))
        .stdout(predicate::str::contains("status"))
        .stderr(predicate::str::is_empty());

    assert!(!plist.exists());
}

#[test]
fn sync_help_hides_running_process_override() {
    cmd()
        .args(["sync", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Usage: codexsyncd sync [OPTIONS]"))
        .stdout(predicate::str::contains("--apply"))
        .stdout(predicate::str::contains("--allow-while-codex-running").not())
        .stdout(predicate::str::contains("--codex-running").not());
}

fn cmd() -> Command {
    Command::cargo_bin("codexsyncd").unwrap()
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
            "access_token": fake_jwt(account_id, exp),
            "refresh_token": "test-refresh-token"
        }
    }))
    .unwrap()
}

fn write_test_plist(path: &std::path::Path, interval_seconds: u64) {
    fs::write(
        path,
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.ray.codexsyncd</string>
  <key>StartInterval</key>
  <integer>{interval_seconds}</integer>
</dict>
</plist>
"#
        ),
    )
    .unwrap();
}

fn fake_jwt(account_id: &str, exp: i64) -> String {
    use base64::prelude::*;

    let payload = BASE64_URL_SAFE_NO_PAD.encode(format!(r#"{{"exp":{exp},"sub":"{account_id}"}}"#));
    format!("header.{payload}.sig")
}

fn usage_fixture(rows: &[(&str, f64, Option<f64>)]) -> String {
    let accounts = rows
        .iter()
        .map(|(key, remaining5h, remaining7d)| {
            (
                (*key).to_string(),
                json!({
                    "remaining5h": remaining5h,
                    "remaining7d": remaining7d,
                }),
            )
        })
        .collect::<serde_json::Map<_, _>>();
    json!({ "accounts": accounts }).to_string()
}
