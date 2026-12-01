import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { beginPmailFlow, exchangePmailCode, pmailVerifier } from "../pmail";

test("Pmail flow binds the callback to a host-only cookie and PKCE verifier", () => {
  const { url, cookie } = beginPmailFlow();
  const returnedState = url.searchParams.get("state");
  const browserCookie = cookie.split(";", 1)[0];
  const verifier = pmailVerifier(browserCookie, returnedState);
  assert.match(cookie, /Path=\/; Max-Age=600; HttpOnly; Secure; SameSite=Lax$/);
  assert.equal(url.origin, "https://mail.principles.me");
  assert.ok(verifier);
  assert.equal(url.searchParams.get("challenge"), createHash("sha256").update(verifier).digest("base64url"));
  assert.equal(pmailVerifier(browserCookie, "x".repeat(43)), null);
  assert.equal(pmailVerifier(browserCookie, `${returnedState}\n`), null);
  assert.equal(pmailVerifier(`${browserCookie}; ${browserCookie}`, returnedState), null);
  assert.equal(pmailVerifier(null, returnedState), null);
});

test("Pmail exchange keeps the verifier and service credential off URLs and rejects off-domain identities", async (t) => {
  const fakeFetch = t.mock.method(globalThis, "fetch", async (_url: URL, _init: RequestInit) =>
    Response.json({ subject: "12", email: "somebody@example.com" }));
  assert.equal(await exchangePmailCode("invalid", "v".repeat(43), "secret"), null);
  assert.equal(fakeFetch.mock.callCount(), 0);
  assert.equal(await exchangePmailCode("c".repeat(43), "v".repeat(43), "secret"), null);
  const [url, init] = fakeFetch.mock.calls[0].arguments;
  assert.ok(url instanceof URL);
  assert.ok(init);
  assert.equal(url.href, "https://mail.principles.me/login/principles/exchange");
  assert.equal(init.method, "POST");
  assert.equal(init.redirect, "error");
  assert.deepEqual(JSON.parse(String(init.body)), { code: "c".repeat(43), verifier: "v".repeat(43) });
});
