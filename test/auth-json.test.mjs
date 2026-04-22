import assert from "node:assert/strict";
import test from "node:test";
import { decodeJwtPayload } from "../src/auth-json.mjs";

test("decodeJwtPayload decodes a base64url payload", () => {
  const payload = Buffer.from(JSON.stringify({ exp: 123, sub: "acct" }))
    .toString("base64url");
  const token = `header.${payload}.sig`;

  assert.deepEqual(decodeJwtPayload(token), { exp: 123, sub: "acct" });
});

test("decodeJwtPayload returns null for invalid tokens", () => {
  assert.equal(decodeJwtPayload("not-a-jwt"), null);
  assert.equal(decodeJwtPayload(null), null);
});
