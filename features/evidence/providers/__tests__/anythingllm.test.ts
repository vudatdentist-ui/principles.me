import assert from "node:assert/strict";
import test from "node:test";
import { libraryConfig, SharedLibrary } from "../anythingllm-library";
import { projectEvidenceForClient } from "../../client-reference";
import { combineLibrarySources } from "../../library-answer";

const config = {
  key: "fixture",
  slug: "shared-books",
  endpoint: "https://books.example/api/v1/workspace/shared-books",
};
test("book search stays inside the configured workspace and returns attributed text", async () => {
  const provider = new SharedLibrary(config, async (url, options) => {
    assert.equal(url, config.endpoint + "/vector-search");
    assert.equal(options?.redirect, "error");
    assert.deepEqual(JSON.parse(String(options?.body)), {
      query: "kỷ luật",
      topN: 8,
    });
    return Response.json({
      results: [
        {
          text: "Keep a record of decisions.",
          metadata: {
            title: "Decision Journal",
            url: "file:///private/book.pdf",
          },
        },
        { text: "missing title", metadata: { title: "" } },
      ],
    });
  });
  const hits = await provider.search("kỷ luật");
  assert.equal(hits.length, 1);
  const ref = projectEvidenceForClient(hits[0]);
  assert.equal(ref.title, "Decision Journal");
  assert.equal(ref.snippet, "Keep a record of decisions.");
  assert.equal(ref.url, null);
});
test("provider failures and unexpected catalog scopes do not produce citations", async () => {
  assert.throws(() => libraryConfig({ ANYTHINGLLM_API_KEY: "fixture" }));
  const offline = new SharedLibrary(
    config,
    async () => new Response("", { status: 503 }),
  );
  await assert.rejects(offline.search("risk"));
  const wrong = new SharedLibrary(config, async () =>
    Response.json({ workspace: [{ slug: "private", documents: [] }] }),
  );
  await assert.rejects(wrong.books());
});

test("library search interleaves perspectives, deduplicates passages and limits one book's dominance", async () => {
  const provider = new SharedLibrary(config, async () => Response.json({ results: [
    { text: "First passage", metadata: { title: "Book A", pageNumber: 25 } },
    { text: "Second passage", metadata: { title: "Book A" } },
    { text: "Third passage", metadata: { title: "Book A" } },
    { text: "Fourth passage", metadata: { title: "Book A" } },
    { text: "Opposing passage", metadata: { title: "Book B" } },
  ] }));
  const hits = await provider.search("trade-offs");
  const sources = combineLibrarySources([hits, [hits[0], hits[4]]]);
  assert.deepEqual(sources.map(({ key, title }) => [key, title]), [
    ["R1", "Book A"], ["R2", "Book A"], ["R3", "Book B"], ["R4", "Book A"],
  ]);
  assert.deepEqual(sources[0].positions, ["25"]);
});
