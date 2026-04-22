import { usageForAccount } from "./usage.mjs";

export function selectBestAccount(accounts, usageMap, options = {}) {
  const now = options.now ?? Date.now();
  const minTokenMs = options.minTokenMs ?? 15 * 60 * 1000;
  const candidates = accounts
    .filter((account) => account.expiresAt && account.expiresAt - now > minTokenMs)
    .map((account) => ({
      ...account,
      usage: usageForAccount(usageMap, account),
    }));

  if (candidates.length === 0) {
    return null;
  }

  candidates.sort(compareCandidates);
  return candidates[0];
}

export function compareCandidates(a, b) {
  const a5h = metric(a, "remaining5h");
  const b5h = metric(b, "remaining5h");
  if (a5h !== b5h) {
    return b5h - a5h;
  }

  const a7d = metric(a, "remaining7d");
  const b7d = metric(b, "remaining7d");
  if (a7d !== b7d) {
    return b7d - a7d;
  }

  if ((a.updatedAt ?? 0) !== (b.updatedAt ?? 0)) {
    return (b.updatedAt ?? 0) - (a.updatedAt ?? 0);
  }

  return String(a.email ?? a.accountId ?? "").localeCompare(String(b.email ?? b.accountId ?? ""));
}

function metric(account, key) {
  const value = account.usage?.[key];
  return Number.isFinite(value) ? value : -1;
}
