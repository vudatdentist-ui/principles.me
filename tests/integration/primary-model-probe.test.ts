import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

test("the primary model probe requires structured output and publishes only status", async () => {
  let mode: "ready" | "failed" | "redirect" | "invalid" = "ready";
  let followedRedirect = false;
  const server = createServer((request, response) => {
    const authenticated = request.headers.authorization === "Bearer fixture-route-key";
    if (request.url === "/redirected") followedRedirect = true;
    if (request.url !== "/v1/responses" || request.method !== "POST" || !authenticated) {
      response.writeHead(401).end();
      return;
    }
    request.resume();
    if (mode === "redirect") {
      response.writeHead(302, { location: "/redirected" }).end();
      return;
    }
    if (mode === "failed") {
      response.writeHead(530).end("upstream response must stay private");
      return;
    }
    const text = mode === "ready" ? '{"ok":true}' : "private fixture content";
    response.writeHead(200, { "content-type": "application/json" }).end(
      JSON.stringify({ output: [{ type: "message", content: [{ type: "output_text", text }] }] }),
    );
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  try {
    const endpoint = `http://127.0.0.1:${(server.address() as AddressInfo).port}/v1`;
    const script = fileURLToPath(new URL("../../scripts/probe-primary-model.mjs", import.meta.url));
    const run = () => promisify(execFile)(process.execPath, [script], {
      env: {
        NODE_ENV: "test",
        LITELLM_BASE_URL: endpoint,
        LITELLM_API_KEY: "fixture-route-key",
        LITELLM_MODEL: "fixture-model",
      },
      timeout: 5_000,
    });
    const check = async (status: string, httpStatus?: number) => {
      if (status === "ready") return verifyOutput((await run()).stdout, status, httpStatus);
      await assert.rejects(run(), (error: { code?: number; stdout?: string; stderr?: string }) => {
        assert.equal(error.code, 1);
        assert.equal(error.stderr, "");
        verifyOutput(error.stdout ?? "", status, httpStatus);
        return true;
      });
    };
    await check("ready", 200);
    mode = "failed";
    await check("upstream_http_error", 530);
    mode = "invalid";
    await check("invalid_response", 200);
    mode = "redirect";
    await check("transport_error");
    assert.equal(followedRedirect, false);
  } finally {
    await new Promise<void>((resolve) => server.close(() => resolve()));
  }
});

function verifyOutput(stdout: string, status: string, httpStatus?: number) {
  const answer = JSON.parse(stdout);
  if (httpStatus === undefined) {
    assert.deepEqual(answer, { status });
  } else {
    assert.ok(Number.isInteger(answer.elapsedMs) && answer.elapsedMs >= 0);
    assert.deepEqual(answer, { status, httpStatus, elapsedMs: answer.elapsedMs });
  }
}
