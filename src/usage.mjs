import { existsSync } from "node:fs";
import { readJson } from "./auth-json.mjs";

export async function loadUsageMap(usageFile) {
  if (!usageFile || !existsSync(usageFile)) {
    return new Map();
  }

  const data = await readJson(usageFile);
  const rows = data?.accounts && typeof data.accounts === "object" ? data.accounts : {};
  const map = new Map();

  for (const [key, value] of Object.entries(rows)) {
    if (!value || typeof value !== "object") {
      continue;
    }
    map.set(key.toLowerCase(), {
      remaining5h: normalizePercent(value.remaining5h),
      remaining7d: normalizePercent(value.remaining7d),
    });
  }

  return map;
}

export function usageForAccount(usageMap, account) {
  if (!usageMap || usageMap.size === 0) {
    return null;
  }

  const keys = [account.email, account.accountId].filter(Boolean).map((value) => value.toLowerCase());
  for (const key of keys) {
    if (usageMap.has(key)) {
      return usageMap.get(key);
    }
  }

  return null;
}

function normalizePercent(value) {
  if (value === undefined || value === null || value === "") {
    return null;
  }

  const number = typeof value === "string" ? Number(value.replace(/%$/, "")) : Number(value);
  if (!Number.isFinite(number)) {
    return null;
  }
  return Math.max(0, Math.min(100, number));
}
