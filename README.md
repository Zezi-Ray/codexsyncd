# codex-auth-syncd

Native Rust CLI for selecting a Codex login state from CodexBar's managed Codex homes before future Codex launches.

It does not patch Codex, run a proxy, or hot-swap accounts inside a running Codex TUI. It only updates `~/.codex/auth.json`, so it affects the next Codex process that reads that file.

## Build

```bash
cargo build --release
```

The release binary is:

```bash
./target/release/codex-auth-syncd
```

You can either run that path directly or install it into Cargo's bin directory:

```bash
cargo install --path .
```

## Commands

Dry run:

```bash
./target/release/codex-auth-syncd sync --dry-run
```

Apply once:

```bash
./target/release/codex-auth-syncd sync --apply
```

Show current status without changing auth, state, or LaunchAgents:

```bash
./target/release/codex-auth-syncd status
```

Install a LaunchAgent that runs every 5 minutes:

```bash
./target/release/codex-auth-syncd install-agent
```

Remove the LaunchAgent:

```bash
./target/release/codex-auth-syncd uninstall-agent
```

## Sync Options

```bash
./target/release/codex-auth-syncd sync \
  [--dry-run|--apply] \
  [--usage-file file] \
  [--json] \
  [--allow-while-codex-running] \
  [--accounts path] \
  [--target path] \
  [--min-token-minutes n]
```

Defaults:

- Accounts file: `~/Library/Application Support/CodexBar/managed-codex-accounts.json`
- Target auth file: `~/.codex/auth.json`
- State file: `~/.codex/codex-auth-syncd/state.json`
- Minimum token lifetime: 15 minutes
- LaunchAgent interval: 300 seconds

## Status Options

```bash
./target/release/codex-auth-syncd status \
  [--json] \
  [--usage-file file] \
  [--accounts path] \
  [--target path] \
  [--min-token-minutes n]
```

`status` is read-only. It reports the target auth path, current target account id, selected candidate, total accounts, valid candidate count, whether Codex is running, whether the default LaunchAgent plist exists, and usage source.

## Behavior

- Reads CodexBar account metadata and each managed home's `auth.json`.
- Skips expired tokens and tokens expiring within `--min-token-minutes`.
- Optionally reads usage from a JSON file.
- Sorts candidates by highest `remaining5h`, highest `remaining7d`, freshest CodexBar update time, then email.
- If no usage file is provided, falls back to the freshest valid CodexBar auth state.
- Skips switching while a `codex` process is running unless `--allow-while-codex-running` is set.
- `--dry-run` does not modify the target auth file and does not write state.
- `--apply` backs up the target auth to `<target>.bak.codex-auth-syncd`, atomically replaces it, tries to set permissions to `0600`, and writes state.

## Usage File

CodexBar stores valid account homes locally, but this project does not depend on a stable local per-account quota cache. If you have a usage source, provide it as JSON:

```json
{
  "accounts": {
    "user-a@example.com": {
      "remaining5h": 97,
      "remaining7d": 100
    },
    "00000000-0000-4000-8000-000000000001": {
      "remaining5h": 50,
      "remaining7d": 84
    }
  }
}
```

Run with:

```bash
./target/release/codex-auth-syncd sync --apply --usage-file /path/to/usage.json
```

## LaunchAgent

`install-agent` writes and loads `~/Library/LaunchAgents/com.ray.codex-auth-syncd.plist`.

The generated plist runs:

```bash
codex-auth-syncd sync --apply
```

It uses the release binary at `target/release/codex-auth-syncd` when present, otherwise the current executable path. Logs are written to:

```text
~/Library/Logs/com.ray.codex-auth-syncd/stdout.log
~/Library/Logs/com.ray.codex-auth-syncd/stderr.log
```

## Safety

The default LaunchAgent behavior skips switching if a `codex` process is already running. This keeps the disk login state from changing under an active TUI.

`--help` and subcommand `--help` only print usage and do not install, uninstall, or switch auth files.
