import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import test from "node:test";
import { GET as catalog, POST as search } from "../../app/api/library/route";
import { POST as retiredUpload } from "../../app/api/library/import/route";
import {
  GET as readPractice,
  POST as writePractice,
} from "../../app/api/practice/route";
import { createAccount, createSession } from "../../features/auth/repository";
import { hashPassword } from "../../features/auth/password";
import { appendTurn } from "../../features/practice/repository";
import { optionalSession } from "../../features/auth/session";
import { closeDatabaseForTests } from "../../lib/db/client";

test("a shared book passage can start a private case without sharing it with another reader", async () => {
  const requests: string[] = [];
  const title = "Fixture Book";
  const book = { title: `${title} — Prebuilt RAG` };
  const text = "Record the assumption before the decision.";
  let syntheses = 0;
  const coached: string[] = [];
  const feedback = { strength: "Bạn nêu yêu cầu rõ.", adjustment: "Thử đề xuất mốc cụ thể.", example: "Ta chốt một phần vào thứ Sáu nhé?" };
  const service = createServer(async (request, response) => {
    requests.push(request.method + " " + request.url);
    if (request.url === "/fallback/v1/chat/completions") {
      assert.equal(request.headers.authorization, "Bearer fixture-fallback");
      response.writeHead(503).end();
      return;
    }
    const isModel = request.url === "/v1/responses";
    if (request.headers.authorization !== (isModel ? "Bearer fixture-model" : "Bearer fixture-library")) {
      response.writeHead(401).end();
      return;
    }
    response.setHeader("Content-Type", "application/json");
    if (isModel) {
      const chunks = [];
      for await (const chunk of request) chunks.push(chunk);
      const body = JSON.parse(Buffer.concat(chunks).toString());
      const coaching = String(body.instructions).includes("Coach the participant");
      if (coaching) coached.push(JSON.stringify(body));
      const result = coaching ? feedback : String(body.instructions).includes("Plan three")
        ? { queries: ["decision journal", "decision exceptions", "assumptions and deadlines"] }
        : {
            summary: "Hãy ghi lại giả định trước khi quyết định.",
            points: [{ title: "Ghi lại giả định", text: "Việc này giúp bạn đối chiếu với kết quả sau đó.", sources: ["R1"] }],
            limits: ++syntheses === 1 ? "R1 chỉ bàn về giả định." : "",
          };
      response.end(JSON.stringify({ model: "fixture-gpt", output: [
        { type: "message", content: [{ type: "output_text", text: JSON.stringify(result) }] },
      ] }));
      return;
    }
    response.end(
      JSON.stringify(
        request.method === "GET"
          ? {
              workspace: [
                {
                  slug: "books",
                  documents: [{ metadata: JSON.stringify(book) }],
                },
              ],
            }
          : { results: [{ text, metadata: book }] },
      ),
    );
  });
  await new Promise<void>((resolve) => service.listen(0, "127.0.0.1", resolve));
  try {
    const origin = "http://127.0.0.1:3000";
    process.env.AUTH_SIGNUP_MODE = "open";
    process.env.ANYTHINGLLM_BASE_URL =
      "http://127.0.0.1:" + (service.address() as AddressInfo).port;
    process.env.ANYTHINGLLM_LIBRARY_WORKSPACE = "books";
    process.env.ANYTHINGLLM_API_KEY = "fixture-library";
    process.env.LITELLM_BASE_URL = process.env.ANYTHINGLLM_BASE_URL + "/v1";
    process.env.LITELLM_API_KEY = "fixture-model";
    process.env.DEEPSEEK_BASE_URL = process.env.ANYTHINGLLM_BASE_URL + "/fallback/v1";
    process.env.DEEPSEEK_API_KEY = "fixture-fallback";
    const passwordHash = await hashPassword("private case fixture password");
    async function account() {
      const user = await createAccount({
        email: randomUUID() + "@example.test",
        passwordHash,
      });
      return "principles_session=" + (await createSession(user.userId));
    }
    const [owner, peer] = await Promise.all([account(), account()]);
    function req(path: string, cookie: string, body?: unknown) {
      return new Request(origin + path, {
        headers: { cookie, origin, "content-type": "application/json" },
        method: body ? "POST" : "GET",
        body: body ? JSON.stringify(body) : undefined,
      });
    }
    assert.equal((await catalog(req("/api/library", ""))).status, 401);
    assert.deepEqual(await (await catalog(req("/api/library", peer))).json(), {
      books: [title],
    });
    assert.equal(retiredUpload().status, 410);
    const hit = await search(req("/api/library", owner, { query: "decision" }));
    assert.equal(hit.status, 200);
    const { answer, references, model } = await hit.json();
    assert.match(answer.summary, /giả định/);
    assert.equal(answer.limits, "");
    assert.deepEqual(answer.points[0].sources, [references[0].key]);
    assert.equal(model, "fixture-gpt");
    assert.equal(references[0].snippet, text);
    assert.equal(references[0].title, title);
    assert.equal(requests.filter((item) => item === "POST /api/v1/workspace/books/vector-search").length, 4);
    assert.equal(requests.filter((item) => item === "POST /v1/responses").length, 3);
    assert.equal(requests.filter((item) => item === "POST /fallback/v1/chat/completions").length, 1);
    const usedRequests = requests.length;
    const id = randomUUID();
    const goal = "Agree on a realistic deadline";
    const note = await writePractice(
      req("/api/practice", owner, { kind: "note", id, situation: text, goal }),
    );
    assert.equal(note.status, 200);
    assert.equal((await note.json()).note.goal, goal);
    assert.equal(
      (await readPractice(req("/api/practice?case=" + id, peer))).status,
      404,
    );
    assert.equal(
      (await readPractice(req("/api/practice?case=" + id, owner))).status,
      200,
    );
    assert.equal(requests.length, usedRequests);
    const session = await optionalSession(req("/api/practice", owner));
    assert.ok(session);
    const opening = randomUUID();
    const turn = randomUUID();
    const reply = "Could we move the deadline?";
    await appendTurn(session.workspace.id, id, { id: opening, parentId: null, reply: null, counterpart: "When can you deliver?" });
    await appendTurn(session.workspace.id, id, { id: turn, parentId: opening, reply, counterpart: "I need a date we can explain." });
    const askForFeedback = { kind: "feedback", caseId: id, turnId: turn, locale: "vi" };
    assert.equal((await writePractice(req("/api/practice", peer, askForFeedback))).status, 404);
    assert.equal((await writePractice(req("/api/practice", owner, { ...askForFeedback, turnId: opening }))).status, 404);
    assert.equal(coached.length, 0);
    const advice = await writePractice(req("/api/practice", owner, askForFeedback));
    assert.equal(advice.status, 200);
    assert.deepEqual(await advice.json(), { feedback });
    assert.equal(coached.length, 1);
    assert.ok(coached[0].includes(goal) && coached[0].includes(reply));
  } finally {
    await new Promise<void>((resolve, reject) =>
      service.close((error) => (error ? reject(error) : resolve())),
    );
    await closeDatabaseForTests();
  }
});
