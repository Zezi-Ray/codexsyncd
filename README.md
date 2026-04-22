# codex-auth-syncd

Local helper for selecting a Codex login state from CodexBar's managed Codex homes before future Codex launches.

It does not patch Codex, run a proxy, or hot-swap accounts inside a running Codex TUI. It only updates `~/.codex/auth.json`, so it affects the next Codex process that reads that file.

## Current Behavior

- Reads CodexBar account metadata from:
  - `~/Library/Application Support/CodexBar/managed-codex-accounts.json`
  - `~/Library/Application Support/CodexBar/managed-codex-homes/<UUID>/auth.json`
- Skips expired tokens.
- Optionally reads per-account usage from a JSON file.
- If no usage file is provided, falls back to the freshest valid CodexBar auth state.
- Skips switching while a `codex` process is running unless explicitly allowed.
- Replaces `~/.codex/auth.json` atomically and writes a backup first.

## Commands

Dry run:

```bash
npm run sync:dry
```

Apply once:

```bash
npm run sync
```

Install a LaunchAgent that runs every 5 minutes:

```bash
npm run install-agent
```

Remove the LaunchAgent:

```bash
npm run uninstall-agent
```

## Usage File

CodexBar stores valid account homes locally, but this project does not yet depend on a stable local per-account quota cache. If you have a usage source, provide it as JSON:

```json
{
  "accounts": {
    "qiiqiriweoo@example.com": {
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
node src/cli.mjs sync --apply --usage-file /path/to/usage.json
```

Selection order:

1. Highest `remaining5h`
2. Highest `remaining7d`
3. Freshest CodexBar account update time
4. Email as stable tie-breaker

## Safety

Default LaunchAgent behavior uses:

```bash
node src/cli.mjs sync --apply
```

It skips switching if a `codex` process is already running. This keeps the disk login state from changing under an active TUI.
