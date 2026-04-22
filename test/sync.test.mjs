import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { syncOnce } from "../src/sync.mjs";

test("syncOnce does not persist state during dry-run", async () => {
  const root = await mkdtemp(join(tmpdir(), "codex-auth-syncd-"));
  const managedHomePath = join(root, "home-a");
  const accountsPath = join(root, "accounts.json");
  const statePath = join(root, "state.json");
  const targetAuthPath = join(root, "target-auth.json");
  const authPath = join(managedHomePath, "auth.json");

  await mkdir(managedHomePath);
  await writeFile(
    accountsPath,
    JSON.stringify({
      accounts: [
        {
          email: "a@example.com",
          providerAccountID: "acct-a",
          managedHomePath,
          updatedAt: 1,
        },
      ],
    }),
  );
  await writeFile(authPath, JSON.stringify(authJson("acct-a")));

  const result = await syncOnce({
    accountsPath,
    statePath,
    targetAuthPath,
  });

  assert.equal(result.dryRun, true);
  assert.equal(existsSync(statePath), false);
  assert.equal(existsSync(targetAuthPath), false);
});

function authJson(accountId) {
  return {
    tokens: {
      account_id: accountId,
      access_token: fakeJwt({ exp: 1_893_456_000 }),
      refresh_token: "refresh",
    },
  };
}

function fakeJwt(payload) {
  return `header.${Buffer.from(JSON.stringify(payload)).toString("base64url")}.sig`;
}
