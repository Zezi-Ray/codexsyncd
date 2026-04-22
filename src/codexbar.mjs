import { existsSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { getAccountId, getExpiresAtMs, getFileMtimeMs, readJson } from "./auth-json.mjs";

export function defaultCodexBarAccountsPath() {
  return join(
    homedir(),
    "Library/Application Support/CodexBar/managed-codex-accounts.json",
  );
}

export async function loadCodexBarAccounts(accountsPath = defaultCodexBarAccountsPath()) {
  if (!existsSync(accountsPath)) {
    return [];
  }

  const data = await readJson(accountsPath);
  const rows = Array.isArray(data.accounts) ? data.accounts : [];
  const now = Date.now();

  const accounts = [];
  for (const row of rows) {
    if (!row?.managedHomePath) {
      continue;
    }

    const authPath = join(row.managedHomePath, "auth.json");
    if (!existsSync(authPath)) {
      continue;
    }

    let authJson;
    try {
      authJson = await readJson(authPath);
    } catch {
      continue;
    }

    const expiresAt = getExpiresAtMs(authJson);
    const accountId = getAccountId(authJson, row.providerAccountID ?? row.workspaceAccountID ?? null);
    const updatedAt = secondsToMs(row.updatedAt ?? row.lastAuthenticatedAt ?? 0);

    accounts.push({
      email: row.email ?? null,
      id: row.id ?? null,
      accountId,
      authPath,
      managedHomePath: row.managedHomePath,
      expiresAt,
      expired: expiresAt > 0 ? expiresAt <= now : true,
      updatedAt: updatedAt || getFileMtimeMs(authPath),
      workspaceLabel: row.workspaceLabel ?? null,
    });
  }

  return accounts;
}

function secondsToMs(value) {
  if (!Number.isFinite(value) || value <= 0) {
    return 0;
  }
  return value < 1e12 ? value * 1000 : value;
}
