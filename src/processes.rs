use anyhow::{Context, Result};
use std::process::Command;

pub fn has_running_codex_process() -> Result<bool> {
    let output = Command::new("ps")
        .args(["-axo", "pid=,comm=,command="])
        .output()
        .context("failed to inspect running processes with ps")?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let self_pid = std::process::id().to_string();

    Ok(stdout.lines().any(|line| {
        let mut parts = line.split_whitespace();
        let Some(pid) = parts.next() else {
            return false;
        };
        if pid == self_pid {
            return false;
        }
        let Some(comm) = parts.next() else {
            return false;
        };
        let command = parts.collect::<Vec<_>>().join(" ");
        if command.contains("codex-auth-syncd") {
            return false;
        }
        comm == "codex" || command_contains_codex_binary(&command)
    }))
}

fn command_contains_codex_binary(command: &str) -> bool {
    command
        .split_whitespace()
        .any(|part| part == "codex" || part.ends_with("/codex"))
}
