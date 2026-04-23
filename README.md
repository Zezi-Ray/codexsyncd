# codexsyncd

Native Rust CLI for selecting a Codex login state from CodexBar's managed Codex homes before future Codex launches.

It does not patch Codex, run a proxy, or hot-swap accounts inside a running Codex TUI. It only updates `~/.codex/auth.json`, so it affects the next Codex process that reads that file.

## Build

```bash
cargo build --release
```

The release binary is:

```bash
./target/release/codexsyncd
```

Install it as a user-level CLI command:

```bash
cargo install --path . --root ~/.local --locked --offline --force
```

This writes `codexsyncd` to `~/.local/bin`, which is expected to be in `PATH`.

## Commands

Dry run:

```bash
codexsyncd sync --dry-run
```

Apply once:

```bash
codexsyncd sync --apply
```

Show current status without changing auth, state, or LaunchAgents:

```bash
codexsyncd status
```

Install a LaunchAgent that runs every 5 minutes:

```bash
codexsyncd install
```

Remove the LaunchAgent:

```bash
codexsyncd uninstall
```

## Sync Options

```bash
codexsyncd sync \
  [--dry-run|--apply] \
  [--json] \
  [--accounts path] \
  [--target path] \
  [--min-token-minutes n]
```

Defaults:

- Accounts file: `~/Library/Application Support/CodexBar/managed-codex-accounts.json`
- Target auth file: `~/.codex/auth.json`
- State file: `~/.codex/codexsyncd/state.json`
- Minimum token lifetime: 15 minutes
- LaunchAgent interval: 1800 seconds

## Status Options

```bash
codexsyncd status \
  [--json] \
  [--accounts path] \
  [--target path] \
  [--min-token-minutes n]
```

`status` is read-only. It reports the target auth path, current target account id, selected candidate, total accounts, valid candidate count, whether the default LaunchAgent plist exists, and usage source.

## Behavior

- Reads CodexBar account metadata and each managed home's `auth.json`.
- Skips expired tokens and tokens expiring within `--min-token-minutes`.
- Fetches each managed account's live usage from ChatGPT's Codex usage endpoint using the account's Codex OAuth token.
- Refreshes Codex OAuth tokens when they are close to expiry or the usage endpoint reports `token_expired`.
- Sorts candidates by highest `remaining5h`, highest `remaining7d`, freshest CodexBar update time, then email.
- If an account's usage request fails, that account remains valid but has no usage score for the current run.
- Switches the target auth file without checking whether a `codex` process is running.
- `--dry-run` does not modify the target auth file and does not write state.
- `--apply` backs up the target auth to `<target>.bak.codexsyncd`, atomically replaces it, tries to set permissions to `0600`, and writes state.

## LaunchAgent

`install` writes and loads `~/Library/LaunchAgents/com.ray.codexsyncd.plist`.

The generated plist runs:

```bash
codexsyncd sync --apply
```

It uses the release binary at `target/release/codexsyncd` when present, otherwise the current executable path. Logs are written to:

```text
~/Library/Logs/com.ray.codexsyncd/stdout.log
~/Library/Logs/com.ray.codexsyncd/stderr.log
```

## Safety

`--help` and subcommand `--help` only print usage and do not install, uninstall, or switch auth files.
