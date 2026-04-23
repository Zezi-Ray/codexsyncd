mod auth_json;
mod codexbar;
mod launch_agent;
mod selector;
mod status;
mod sync;
mod usage;

use anyhow::Result;
use chrono::{DateTime, Local};
use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "codexsyncd", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    Sync(SyncArgs),
    Status(StatusArgs),
    Install(InstallArgs),
    Uninstall(UninstallArgs),
}

#[derive(Args, Debug, Clone)]
struct SyncArgs {
    #[arg(long, conflicts_with = "dry_run")]
    apply: bool,
    #[arg(long, conflicts_with = "apply")]
    dry_run: bool,
    #[arg(long)]
    json: bool,
    #[arg(long)]
    accounts: Option<PathBuf>,
    #[arg(long)]
    target: Option<PathBuf>,
    #[arg(long, default_value_t = 15)]
    min_token_minutes: i64,
    #[arg(long, hide = true)]
    state: Option<PathBuf>,
    #[arg(long, hide = true)]
    now_ms: Option<i64>,
}

#[derive(Args, Debug, Clone)]
struct StatusArgs {
    #[arg(long)]
    json: bool,
    #[arg(long)]
    accounts: Option<PathBuf>,
    #[arg(long)]
    target: Option<PathBuf>,
    #[arg(long, default_value_t = 15)]
    min_token_minutes: i64,
    #[arg(long, hide = true)]
    now_ms: Option<i64>,
    #[arg(long, hide = true)]
    plist: Option<PathBuf>,
    #[arg(long, hide = true)]
    state: Option<PathBuf>,
}

#[derive(Args, Debug, Clone)]
struct InstallArgs {
    #[arg(long, default_value_t = 1800)]
    interval: u64,
    #[arg(long, hide = true)]
    plist: Option<PathBuf>,
    #[arg(long, hide = true)]
    log_dir: Option<PathBuf>,
    #[arg(long, hide = true)]
    skip_launchctl: bool,
}

#[derive(Args, Debug, Clone)]
struct UninstallArgs {
    #[arg(long, hide = true)]
    plist: Option<PathBuf>,
    #[arg(long, hide = true)]
    skip_launchctl: bool,
}

fn main() {
    let code = match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error:#}");
            1
        }
    };
    std::process::exit(code);
}

fn run() -> Result<i32> {
    let cli = Cli::parse();
    match cli.command.unwrap_or(Command::Sync(SyncArgs::default())) {
        Command::Sync(args) => {
            let options = sync::SyncOptions {
                apply: args.apply,
                accounts_path: args.accounts,
                target_auth_path: args.target,
                state_path: args.state,
                min_token_ms: args.min_token_minutes.max(0).saturating_mul(60_000),
                now_ms: args.now_ms,
            };
            let result = sync::sync_once(options)?;
            print_result(&result, args.json)?;
            Ok(if result.switched || result.skipped {
                0
            } else {
                1
            })
        }
        Command::Status(args) => {
            let options = status::StatusOptions {
                accounts_path: args.accounts,
                target_auth_path: args.target,
                min_token_ms: args.min_token_minutes.max(0).saturating_mul(60_000),
                now_ms: args.now_ms,
                plist_path: args.plist,
                state_path: args.state,
            };
            let result = status::status_once(options)?;
            print_status(&result, args.json)?;
            Ok(0)
        }
        Command::Install(args) => {
            let plist_path = launch_agent::install_launch_agent(launch_agent::InstallOptions {
                interval_seconds: args.interval,
                plist_path: args.plist,
                log_dir: args.log_dir,
                skip_launchctl: args.skip_launchctl,
            })?;
            println!("Installed LaunchAgent: {}", plist_path.display());
            Ok(0)
        }
        Command::Uninstall(args) => {
            let plist_path =
                launch_agent::uninstall_launch_agent(launch_agent::UninstallOptions {
                    plist_path: args.plist,
                    skip_launchctl: args.skip_launchctl,
                })?;
            println!("Removed LaunchAgent: {}", plist_path.display());
            Ok(0)
        }
    }
}

impl Default for SyncArgs {
    fn default() -> Self {
        Self {
            apply: false,
            dry_run: true,
            json: false,
            accounts: None,
            target: None,
            min_token_minutes: 15,
            state: None,
            now_ms: None,
        }
    }
}

fn print_result(result: &sync::SyncResult, as_json: bool) -> Result<()> {
    if as_json {
        println!("{}", serde_json::to_string_pretty(result)?);
        return Ok(());
    }

    let selected = result
        .selected
        .as_ref()
        .map(|account| {
            let suffix = account
                .account_id
                .as_deref()
                .map(|id| id.chars().rev().take(6).collect::<String>())
                .map(|s| s.chars().rev().collect::<String>())
                .unwrap_or_default();
            format!(
                "{} ({suffix})",
                account.email.as_deref().unwrap_or("unknown")
            )
        })
        .unwrap_or_else(|| "none".to_string());

    println!("selected: {selected}");
    println!("reason: {}", result.reason.as_deref().unwrap_or("unknown"));
    println!("switched: {}", result.switched);
    println!("dryRun: {}", result.dry_run);
    println!("usageSource: {}", result.usage_source);
    Ok(())
}

fn print_status(result: &status::StatusResult, as_json: bool) -> Result<()> {
    if as_json {
        println!("{}", serde_json::to_string_pretty(result)?);
        return Ok(());
    }

    let selected = result
        .selected
        .as_ref()
        .map(|account| {
            let suffix = account
                .account_id
                .as_deref()
                .map(|id| id.chars().rev().take(6).collect::<String>())
                .map(|s| s.chars().rev().collect::<String>())
                .unwrap_or_default();
            format!(
                "{} ({suffix})",
                account.email.as_deref().unwrap_or("unknown")
            )
        })
        .unwrap_or_else(|| "none".to_string());

    println!("targetAuthPath: {}", result.target_auth_path.display());
    println!("current: {}", format_current_account(result));
    println!(
        "nextApplyAt: {}",
        format_optional_time(result.next_apply_at.as_deref())
    );
    println!("selected: {selected}");
    if let Some(account) = result.selected.as_ref() {
        println!("selectedUsage: {}", format_usage(account.usage));
    }
    println!(
        "accounts: {}/{} valid",
        result.valid_candidates_count, result.accounts_count
    );
    if !result.accounts.is_empty() {
        println!("accountUsages:");
        for account in &result.accounts {
            println!(
                "  {}: {}",
                format_account_label(account),
                format_usage(account.usage)
            );
        }
    }
    println!("launchAgentInstalled: {}", result.launch_agent_installed);
    println!("usageSource: {}", result.usage_source);
    Ok(())
}

fn format_optional_time(value: Option<&str>) -> String {
    value
        .map(format_time)
        .unwrap_or_else(|| "unknown".to_string())
}

fn format_time(value: &str) -> String {
    DateTime::parse_from_rfc3339(value)
        .map(|time| {
            time.with_timezone(&Local)
                .format("%Y-%m-%d %H:%M:%S %Z")
                .to_string()
        })
        .unwrap_or_else(|_| value.to_string())
}

fn format_current_account(result: &status::StatusResult) -> String {
    result
        .current
        .as_ref()
        .map(|account| account.email.as_deref().unwrap_or("unknown").to_string())
        .unwrap_or_else(|| "none".to_string())
}

fn format_account_label(account: &sync::AccountSummary) -> String {
    let suffix = account
        .account_id
        .as_deref()
        .map(account_id_suffix)
        .unwrap_or_default();
    format!(
        "{} ({suffix})",
        account.email.as_deref().unwrap_or("unknown")
    )
}

fn account_id_suffix(id: &str) -> String {
    let reversed = id.chars().rev().take(6).collect::<String>();
    reversed.chars().rev().collect()
}

fn format_usage(usage: Option<usage::Usage>) -> String {
    let Some(usage) = usage else {
        return "5h=unknown 7d=unknown".to_string();
    };
    let mut parts = Vec::new();
    if let Some(remaining5h) = usage.remaining5h {
        parts.push(format!("5h={}", format_percent(remaining5h)));
    }
    if let Some(remaining7d) = usage.remaining7d {
        parts.push(format!("7d={}", format_percent(remaining7d)));
    }
    if parts.is_empty() {
        "5h=unknown 7d=unknown".to_string()
    } else {
        parts.join(" ")
    }
}

fn format_percent(value: f64) -> String {
    format!("{value}")
}
