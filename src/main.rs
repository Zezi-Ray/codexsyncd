mod auth_json;
mod codexbar;
mod launch_agent;
mod processes;
mod selector;
mod status;
mod sync;
mod usage;

use anyhow::Result;
use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "codex-auth-syncd", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    Sync(SyncArgs),
    Status(StatusArgs),
    InstallAgent(InstallAgentArgs),
    UninstallAgent(UninstallAgentArgs),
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
    allow_while_codex_running: bool,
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
    #[arg(long, hide = true)]
    codex_running: Option<bool>,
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
    codex_running: Option<bool>,
}

#[derive(Args, Debug, Clone)]
struct InstallAgentArgs {
    #[arg(long, default_value_t = 300)]
    interval: u64,
    #[arg(long, hide = true)]
    plist: Option<PathBuf>,
    #[arg(long, hide = true)]
    log_dir: Option<PathBuf>,
    #[arg(long, hide = true)]
    skip_launchctl: bool,
}

#[derive(Args, Debug, Clone)]
struct UninstallAgentArgs {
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
                allow_while_codex_running: args.allow_while_codex_running,
                accounts_path: args.accounts,
                target_auth_path: args.target,
                state_path: args.state,
                min_token_ms: args.min_token_minutes.max(0).saturating_mul(60_000),
                now_ms: args.now_ms,
                codex_running_override: args.codex_running,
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
                codex_running_override: args.codex_running,
            };
            let result = status::status_once(options)?;
            print_status(&result, args.json)?;
            Ok(0)
        }
        Command::InstallAgent(args) => {
            let plist_path = launch_agent::install_launch_agent(launch_agent::InstallOptions {
                interval_seconds: args.interval,
                plist_path: args.plist,
                log_dir: args.log_dir,
                skip_launchctl: args.skip_launchctl,
            })?;
            println!("Installed LaunchAgent: {}", plist_path.display());
            Ok(0)
        }
        Command::UninstallAgent(args) => {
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
            allow_while_codex_running: false,
            accounts: None,
            target: None,
            min_token_minutes: 15,
            state: None,
            now_ms: None,
            codex_running: None,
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
    println!(
        "currentTargetAccountId: {}",
        result
            .current_target_account_id
            .as_deref()
            .unwrap_or("none")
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
    println!("codexRunning: {}", result.codex_running);
    println!("launchAgentInstalled: {}", result.launch_agent_installed);
    println!("usageSource: {}", result.usage_source);
    Ok(())
}

fn format_account_label(account: &sync::AccountSummary) -> String {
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
}

fn format_usage(usage: Option<usage::Usage>) -> String {
    let Some(usage) = usage else {
        return "5h=unknown 7d=unknown".to_string();
    };
    format!(
        "5h={} 7d={}",
        format_percent(usage.remaining5h),
        format_percent(usage.remaining7d)
    )
}

fn format_percent(value: Option<f64>) -> String {
    value
        .map(|number| format!("{number}"))
        .unwrap_or_else(|| "unknown".to_string())
}
