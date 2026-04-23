use crate::codexbar::home_dir;
use crate::usage::UsageSource;
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const LABEL: &str = "com.ray.codex-auth-syncd";

#[derive(Debug, Clone)]
pub struct InstallOptions {
    pub interval_seconds: u64,
    pub usage_source: UsageSource,
    pub plist_path: Option<PathBuf>,
    pub log_dir: Option<PathBuf>,
    pub skip_launchctl: bool,
}

#[derive(Debug, Clone)]
pub struct UninstallOptions {
    pub plist_path: Option<PathBuf>,
    pub skip_launchctl: bool,
}

pub fn default_plist_path() -> PathBuf {
    home_dir().join(format!("Library/LaunchAgents/{LABEL}.plist"))
}

pub fn default_log_dir() -> PathBuf {
    home_dir().join(format!("Library/Logs/{LABEL}"))
}

pub fn install_launch_agent(options: InstallOptions) -> Result<PathBuf> {
    let plist_path = options.plist_path.unwrap_or_else(default_plist_path);
    let log_dir = options.log_dir.unwrap_or_else(default_log_dir);

    if let Some(parent) = plist_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    fs::create_dir_all(&log_dir)
        .with_context(|| format!("failed to create {}", log_dir.display()))?;
    fs::write(
        &plist_path,
        build_launch_agent_plist(
            options.interval_seconds,
            options.usage_source,
            &resolve_program_path()?,
            &log_dir,
        ),
    )
    .with_context(|| format!("failed to write {}", plist_path.display()))?;

    if !options.skip_launchctl {
        bootout().ok();
        bootstrap(&plist_path)?;
        kickstart()?;
    }

    Ok(plist_path)
}

pub fn uninstall_launch_agent(options: UninstallOptions) -> Result<PathBuf> {
    let plist_path = options.plist_path.unwrap_or_else(default_plist_path);
    if plist_path.exists() {
        if !options.skip_launchctl {
            bootout().ok();
        }
        fs::remove_file(&plist_path)
            .with_context(|| format!("failed to remove {}", plist_path.display()))?;
    }
    Ok(plist_path)
}

pub fn build_launch_agent_plist(
    interval_seconds: u64,
    usage_source: UsageSource,
    program_path: &Path,
    log_dir: &Path,
) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{label}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{program}</string>
    <string>sync</string>
    <string>--apply</string>
    <string>--usage-source</string>
    <string>{usage_source}</string>
  </array>
  <key>StartInterval</key>
  <integer>{interval}</integer>
  <key>RunAtLoad</key>
  <true/>
  <key>StandardOutPath</key>
  <string>{stdout}</string>
  <key>StandardErrorPath</key>
  <string>{stderr}</string>
</dict>
</plist>
"#,
        label = LABEL,
        program = xml_escape(&program_path.display().to_string()),
        usage_source = usage_source,
        interval = interval_seconds,
        stdout = xml_escape(&log_dir.join("stdout.log").display().to_string()),
        stderr = xml_escape(&log_dir.join("stderr.log").display().to_string()),
    )
}

fn resolve_program_path() -> Result<PathBuf> {
    let current = std::env::current_exe().context("failed to resolve current executable")?;
    let release_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/release/codex-auth-syncd");
    if release_path.exists() {
        Ok(release_path)
    } else {
        Ok(current)
    }
}

fn bootout() -> Result<()> {
    run_launchctl(
        "bootout",
        ["bootout".to_string(), format!("{}/{}", gui_domain(), LABEL)],
    )
}

fn bootstrap(plist_path: &Path) -> Result<()> {
    run_launchctl(
        "bootstrap",
        [
            "bootstrap".to_string(),
            gui_domain(),
            plist_path.display().to_string(),
        ],
    )
}

fn kickstart() -> Result<()> {
    run_launchctl(
        "kickstart",
        [
            "kickstart".to_string(),
            "-k".to_string(),
            format!("{}/{}", gui_domain(), LABEL),
        ],
    )
}

fn run_launchctl<const N: usize>(action: &str, args: [String; N]) -> Result<()> {
    let output = Command::new("launchctl")
        .args(args)
        .output()
        .context("failed to run launchctl")?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if stderr.is_empty() {
            anyhow::bail!("launchctl {action} exited with status {}", output.status);
        }
        anyhow::bail!(
            "launchctl {action} exited with status {}: {stderr}",
            output.status
        );
    }
}

fn gui_domain() -> String {
    format!("gui/{}", unsafe { libc::getuid() })
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
