import assert from "node:assert/strict";
import test from "node:test";
import { selectBestAccount } from "../src/selector.mjs";

const now = Date.UTC(2026, 3, 22);

test("selectBestAccount prefers highest 5h remaining usage", () => {
  const usage = new Map([
    ["a@example.com", { remaining5h: 20, remaining7d: 100 }],
    ["b@example.com", { remaining5h: 90, remaining7d: 50 }],
  ]);
  const selected = selectBestAccount(
    [
      account("a@example.com", "a", now + 60_000_000, 10),
      account("b@example.com", "b", now + 60_000_000, 1),
    ],
    usage,
    { now },
  );

  assert.equal(selected.email, "b@example.com");
});

test("selectBestAccount skips accounts with tokens expiring too soon", () => {
  const selected = selectBestAccount(
    [
      account("soon@example.com", "soon", now + 30_000, 100),
      account("later@example.com", "later", now + 60_000_000, 1),
    ],
    new Map(),
    { now, minTokenMs: 15 * 60 * 1000 },
  );

  assert.equal(selected.email, "later@example.com");
});

test("selectBestAccount falls back to freshest valid account without usage", () => {
  const selected = selectBestAccount(
    [
      account("old@example.com", "old", now + 60_000_000, 1),
      account("fresh@example.com", "fresh", now + 60_000_000, 2),
    ],
    new Map(),
    { now },
  );

  assert.equal(selected.email, "fresh@example.com");
});

function account(email, accountId, expiresAt, updatedAt) {
  return {
    email,
    accountId,
    expiresAt,
    updatedAt,
    authPath: `/tmp/${accountId}/auth.json`,
  };
}
