import { existsSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { atomicCopyFile, backupFileIfPresent, readJson, writeJson } from "./auth-json.mjs";
import { loadCodexBarAccounts } from "./codexbar.mjs";
import { hasRunningCodexProcess } from "./processes.mjs";
import { selectBestAccount } from "./selector.mjs";
import { loadUsageMap } from "./usage.mjs";

export function defaultTargetAuthPath() {
  return join(homedir(), ".codex/auth.json");
}

export function defaultStatePath() {
  return join(homedir(), ".codex/codex-auth-syncd/state.json");
}

export async function syncOnce(options = {}) {
  const accounts = await loadCodexBarAccounts(options.accountsPath);
  const usageMap = await loadUsageMap(options.usageFile);
  const selected = selectBestAccount(accounts, usageMap, {
    minTokenMs: options.minTokenMs,
    now: options.now,
  });

  const targetAuthPath = options.targetAuthPath ?? defaultTargetAuthPath();
  const statePath = options.statePath ?? defaultStatePath();
  const codexRunning = await hasRunningCodexProcess();
  const dryRun = options.apply !== true;

  const result = {
    dryRun,
    switched: false,
    skipped: false,
    reason: null,
    targetAuthPath,
    selected: selected ? summarizeAccount(selected) : null,
    accounts: accounts.map(summarizeAccount),
    usageSource: options.usageFile ? "file" : "none",
  };

  if (!selected) {
    result.skipped = true;
    result.reason = "no-valid-codexbar-account";
    await maybePersistState(statePath, result);
    return result;
  }

  if (codexRunning && options.allowWhileCodexRunning !== true) {
    result.skipped = true;
    result.reason = "codex-process-running";
    await maybePersistState(statePath, result);
    return result;
  }

  if (dryRun) {
    result.skipped = true;
    result.reason = "dry-run";
    await maybePersistState(statePath, result);
    return result;
  }

  const current = existsSync(targetAuthPath) ? await readJson(targetAuthPath).catch(() => null) : null;
  const currentAccountId = current?.tokens?.account_id ?? current?.accountId ?? null;
  if (currentAccountId && currentAccountId === selected.accountId) {
    result.skipped = true;
    result.reason = "already-selected";
    await maybePersistState(statePath, result);
    return result;
  }

  const backupPath = `${targetAuthPath}.bak.codex-auth-syncd`;
  await backupFileIfPresent(targetAuthPath, backupPath);
  atomicCopyFile(selected.authPath, targetAuthPath);
  result.switched = true;
  result.reason = "switched";
  result.backupPath = backupPath;
  await maybePersistState(statePath, result);
  return result;
}

function summarizeAccount(account) {
  return {
    email: account.email,
    accountId: account.accountId,
    authPath: account.authPath,
    expiresAt: account.expiresAt ? new Date(account.expiresAt).toISOString() : null,
    updatedAt: account.updatedAt ? new Date(account.updatedAt).toISOString() : null,
    usage: account.usage ?? null,
  };
}

async function persistState(statePath, result) {
  await writeJson(statePath, {
    updatedAt: new Date().toISOString(),
    ...result,
  });
}

async function maybePersistState(statePath, result) {
  if (result.dryRun) return;
  await persistState(statePath, result);
}
