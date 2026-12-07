import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const execute = promisify(execFile);
const smoke = fileURLToPath(new URL("../../scripts/smoke-production.mjs", import.meta.url));

test("production canary requires a grounded answer from the current Library", async () => {
  let linked = true;
  const requests: Array<{ authenticated: boolean; external: unknown }> = [];
  const server = createServer(async (request, response) => {
    const authenticated = request.headers.cookie === "principles_session=fixture";
    const json = (body: unknown, status = 200) =>
      response.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify(body));
    if (request.url === "/api/health") {
      return json({ status: "ok", checks: { libraryConfigured: true } });
    }
    if (request.url === "/api/auth/signin") {
      response.setHeader("set-cookie", "principles_session=fixture; HttpOnly");
      return json({});
    }
    if (request.url === "/api/library" && request.method === "POST") {
      const chunks = [];
      for await (const chunk of request) chunks.push(chunk);
      requests.push({ authenticated, external: JSON.parse(Buffer.concat(chunks).toString()).includeExternal });
      if (!authenticated) return json({}, 401);
      return json({
        answer: { summary: "Use evidence when comparing decisions.", points: [{ sources: [linked ? "R1" : "R2"] }] },
        references: [{ key: "R1", sourceType: "shared_library", snippet: "Record assumptions before acting." }],
      });
    }
    if (!authenticated) return json({}, 401);
    if (request.url === "/api/library") return json({ books: ["Fixture Book"] });
    if (request.url === "/api/ask") {
      const events = [
        { type: "sources", private: "ok", references: [{ sourceType: "shared_library" }] },
        { type: "token", token: "Fixture answer" },
        { type: "done" },
      ];
      return response.writeHead(200, { "content-type": "application/x-ndjson" })
        .end(events.map((event) => JSON.stringify(event)).join("\n"));
    }
    return json({});
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  try {
    const url = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
    const run = () => execute(process.execPath, [smoke, url], {
      env: { NODE_ENV: "test", SMOKE_EMAIL: "fixture@example.test", SMOKE_PASSWORD: "fixture-only" },
      timeout: 10_000,
    });
    const success = await run();
    assert.match(success.stdout, /SHARED_LIBRARY_ANSWER_SMOKE=1/);
    assert.deepEqual(requests, [
      { authenticated: false, external: false },
      { authenticated: true, external: false },
    ]);

    linked = false;
    await assert.rejects(run(), /Shared Library smoke did not return a cited book answer/);
  } finally {
    await new Promise<void>((resolve, reject) =>
      server.close((error) => (error ? reject(error) : resolve())),
    );
  }
});
