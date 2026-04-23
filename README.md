# codexsyncd

`codexsyncd` is a native Rust CLI that selects the best available Codex login state from CodexBar's managed Codex homes and writes it to `~/.codex/auth.json`.

It does not patch Codex, run a proxy, or hot-swap an already running Codex TUI. It only changes the auth file on disk, so the main effect is on the next Codex process that reads that file.

## What It Does

- Reads CodexBar's managed account list.
- Loads each managed home's `auth.json`.
- Fetches live Codex usage from ChatGPT's WHAM usage API with that account's OAuth token.
- Refreshes the OAuth token when it is close to expiry or already expired.
- Chooses the best candidate by:
  1. highest `remaining5h`
  2. highest `remaining7d`
  3. freshest CodexBar update time
  4. stable email/account ordering
- Writes the selected auth state to `~/.codex/auth.json`.
- Optionally installs a LaunchAgent that periodically runs `sync --apply`.

## Requirements

- macOS
- CodexBar already installed and logged into one or more Codex accounts
- CodexBar managed accounts file present at:
  `~/Library/Application Support/CodexBar/managed-codex-accounts.json`
- `~/.local/bin` in `PATH` if you want to run the installed binary directly

## Quick Start

Check current state:

```bash
codexsyncd status
```

Preview which account would be selected:

```bash
codexsyncd sync --dry-run
```

Apply the selection once:

```bash
codexsyncd sync --apply
```

Install the periodic LaunchAgent:

```bash
codexsyncd install
```

Remove the LaunchAgent:

```bash
codexsyncd uninstall
```

## Installation

Users do not need to clone the repository if you publish GitHub Releases.

### Option 1: One-line installer for Apple Silicon macOS

```bash
curl -fsSL https://raw.githubusercontent.com/Zezi-Ray/codexsyncd/main/scripts/install.sh | bash
```

Install a specific version:

```bash
curl -fsSL https://raw.githubusercontent.com/Zezi-Ray/codexsyncd/main/scripts/install.sh | VERSION=v0.1.0 bash
```

Custom install directory:

```bash
curl -fsSL https://raw.githubusercontent.com/Zezi-Ray/codexsyncd/main/scripts/install.sh | INSTALL_DIR="$HOME/bin" bash
```

This installer currently supports Apple Silicon macOS only.

### Option 2: Download a prebuilt binary from GitHub Releases

Download the matching macOS asset from the Releases page, then install it into your `PATH`:

```bash
curl -L -o codexsyncd-aarch64-apple-darwin.tar.gz \
  https://github.com/Zezi-Ray/codexsyncd/releases/latest/download/codexsyncd-aarch64-apple-darwin.tar.gz
tar -xzf codexsyncd-aarch64-apple-darwin.tar.gz
chmod +x codexsyncd
mv codexsyncd ~/.local/bin/codexsyncd
```

Published release asset:

- `codexsyncd-aarch64-apple-darwin.tar.gz`

### Option 3: Install with Cargo from GitHub

After the repository is public on GitHub:

```bash
cargo install --git https://github.com/Zezi-Ray/codexsyncd.git
```

### Option 4: Build from source locally

```bash
cargo build --release
install -m 755 ./target/release/codexsyncd ~/.local/bin/codexsyncd
```

## Commands

Show current status:

```bash
codexsyncd status
```

JSON status output:

```bash
codexsyncd status --json
```

Dry-run selection:

```bash
codexsyncd sync --dry-run
```

Apply selection:

```bash
codexsyncd sync --apply
```

Install LaunchAgent with the default 30 minute interval:

```bash
codexsyncd install
```

Install LaunchAgent with a custom interval:

```bash
codexsyncd install --interval 60
```

Remove LaunchAgent:

```bash
codexsyncd uninstall
```

## Command Options

`sync`:

```bash
codexsyncd sync \
  [--dry-run|--apply] \
  [--json] \
  [--accounts path] \
  [--target path] \
  [--min-token-minutes n]
```

`status`:

```bash
codexsyncd status \
  [--json] \
  [--accounts path] \
  [--target path] \
  [--min-token-minutes n]
```

`install`:

```bash
codexsyncd install [--interval seconds]
```

## Usage Interpretation

`codexsyncd` reads live usage from ChatGPT's WHAM usage API.

- Plus-style accounts typically expose both `5h` and `7d` windows.
- Free accounts typically expose only a weekly window, so output only shows `7d`.

Example status output:

```text
currentTargetAccountId: acct-def456
current: free@example.test (def456)
nextApplyAt: 2026-04-23T10:30:00+00:00
selected: example@plus.test (abc123)
selectedUsage: 5h=92 7d=78
accountUsages:
  free@example.test (def456): 7d=100
  plus@example.test (abc123): 5h=92 7d=78
```

If a usage request fails for one account, that account is still considered valid if its token is otherwise valid, but it will not get a usage score for that run.

`nextApplyAt` is estimated from the installed LaunchAgent's `StartInterval` plus the last successful `sync --apply` timestamp in `~/.codex/codexsyncd/state.json`. It is `unknown` when the LaunchAgent is not installed or no previous apply state exists.

## Selection Behavior

- Expired tokens are skipped.
- Tokens expiring within `--min-token-minutes` are skipped unless refresh succeeds first.
- `sync --apply` does not check whether a `codex` process is already running.
- Replacing `~/.codex/auth.json` does not hot-switch the auth state inside an already running Codex session.
- If the selected account is already the current target account, the run is skipped with reason `already-selected`.

## Default Paths

- CodexBar managed accounts:
  `~/Library/Application Support/CodexBar/managed-codex-accounts.json`
- Target auth file:
  `~/.codex/auth.json`
- State file:
  `~/.codex/codexsyncd/state.json`
- LaunchAgent plist:
  `~/Library/LaunchAgents/com.ray.codexsyncd.plist`
- LaunchAgent logs:
  `~/Library/Logs/com.ray.codexsyncd/stdout.log`
  `~/Library/Logs/com.ray.codexsyncd/stderr.log`

When `sync --apply` writes a new target auth file, it also creates a backup:

```text
<target>.bak.codexsyncd
```

Temporary atomic-write files use the `.codexsyncd.*.tmp` suffix.

## LaunchAgent

`codexsyncd install` writes and loads the LaunchAgent:

```text
~/Library/LaunchAgents/com.ray.codexsyncd.plist
```

The installed agent runs:

```bash
codexsyncd sync --apply
```

Default interval:

```text
1800 seconds
```

That is every 30 minutes.

When available, the LaunchAgent prefers the release binary at:

```bash
target/release/codexsyncd
```

Otherwise it uses the current executable path.

## GitHub Actions

This repository includes two GitHub Actions workflows:

- `ci.yml`
  Runs `cargo fmt -- --check` and `cargo test` on pushes and pull requests.
- `release.yml`
  On `v*` tags, builds the Apple Silicon macOS binary and publishes a GitHub Release with `gh`.

Release publishing flow:

```bash
git tag v0.1.0
git push origin v0.1.0
```

The release workflow will:

1. build `codexsyncd` on `macos-14` for `aarch64-apple-darwin`
2. package the binary as `.tar.gz`
3. generate `checksums.txt`
4. create or update the GitHub Release with `gh release create` / `gh release upload`

## Migration From `codex-auth-syncd`

This project was renamed from `codex-auth-syncd` to `codexsyncd`.

Current names:

- binary: `codexsyncd`
- LaunchAgent label: `com.ray.codexsyncd`
- state dir suffix: `codexsyncd`
- backup suffix: `.bak.codexsyncd`

If you still have artifacts from the old name, remove them manually:

```bash
rm -f ~/.local/bin/codex-auth-syncd
rm -f ~/Library/LaunchAgents/com.ray.codex-auth-syncd.plist
rm -rf ~/Library/Logs/com.ray.codex-auth-syncd
```

## Notes

- `status` is read-only.
- `--help` and subcommand `--help` only print usage; they do not install, uninstall, or switch auth files.

## License

Licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE).
