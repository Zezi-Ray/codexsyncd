import { chmodSync, copyFileSync, existsSync, renameSync, statSync } from "node:fs";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";

export function decodeJwtPayload(token) {
  if (!token || typeof token !== "string" || !token.includes(".")) {
    return null;
  }

  const payload = token.split(".")[1];
  const padding = "=".repeat((4 - (payload.length % 4)) % 4);
  try {
    return JSON.parse(
      Buffer.from(
        `${payload}${padding}`.replace(/-/g, "+").replace(/_/g, "/"),
        "base64",
      ).toString("utf8"),
    );
  } catch {
    return null;
  }
}

export function getAccessToken(authJson) {
  return authJson?.tokens?.access_token ?? authJson?.accessToken ?? null;
}

export function getRefreshToken(authJson) {
  return authJson?.tokens?.refresh_token ?? authJson?.refreshToken ?? null;
}

export function getAccountId(authJson, fallback = null) {
  return authJson?.tokens?.account_id ?? authJson?.accountId ?? fallback;
}

export function getExpiresAtMs(authJson) {
  const payload = decodeJwtPayload(getAccessToken(authJson));
  return payload?.exp ? payload.exp * 1000 : 0;
}

export async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}

export function atomicCopyFile(sourcePath, targetPath) {
  const targetDir = dirname(targetPath);
  const tempPath = join(
    targetDir,
    `.${targetPath.split("/").pop()}.codex-auth-syncd.${process.pid}.tmp`,
  );

  copyFileSync(sourcePath, tempPath);
  chmodSync(tempPath, 0o600);
  renameSync(tempPath, targetPath);
  chmodSync(targetPath, 0o600);
}

export async function backupFileIfPresent(targetPath, backupPath) {
  if (!existsSync(targetPath)) {
    return false;
  }

  await mkdir(dirname(backupPath), { recursive: true });
  copyFileSync(targetPath, backupPath);
  chmodSync(backupPath, 0o600);
  return true;
}

export function getFileMtimeMs(path) {
  try {
    return statSync(path).mtimeMs;
  } catch {
    return 0;
  }
}

export async function writeJson(path, value) {
  await mkdir(dirname(path), { recursive: true });
  await writeFile(path, `${JSON.stringify(value, null, 2)}\n`, { mode: 0o600 });
}
