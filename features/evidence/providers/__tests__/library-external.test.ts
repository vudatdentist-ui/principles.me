import assert from "node:assert/strict";
import test from "node:test";
import { libraryExternalSources, libraryWebSearchConfigured } from "../library-external";

test("Library health recognizes either web provider without requiring Brave", () => {
  assert.equal(libraryWebSearchConfigured({ LIBRARY_SEARXNG_URL: "http://searx.test/search" }), true);
  assert.equal(libraryWebSearchConfigured({ BRAVE_SEARCH_API_KEY: "configured" }), true);
  assert.equal(libraryWebSearchConfigured({ LIBRARY_SEARXNG_URL: "file:///tmp/config" }), false);
  assert.equal(libraryWebSearchConfigured({ LIBRARY_SEARXNG_URL: "http://user:pass@searx.test/search" }), false);
  assert.equal(libraryWebSearchConfigured({}), false);
});

test("searches public topics and returns distinct web and research citations", async () => {
  const prior = process.env.LIBRARY_SEARXNG_URL;
  process.env.LIBRARY_SEARXNG_URL = "http://searx.test/search";
  const calls: URL[] = [];
  const text = "Teams surface problems earlier if they can speak up about mistakes safely.";
  const transport: typeof fetch = async (input) => {
    const url = new URL(String(input));
    calls.push(url);
    if (url.host === "searx.test") return Response.json({ results: [
      { title: "Speaking up", content: text, url: "https://example.org/voice#intro" },
      { title: "Invalid result", content: text, url: "javascript:alert(1)" },
    ] });
    assert.equal(url.host, "api.crossref.org");
    return Response.json({ message: { items: [
      { DOI: "10.1234/VOICE", title: ["Voice"], abstract: `<jats:p>${text}</jats:p>`,
        "container-title": ["Example Journal"], published: { "date-parts": [[2021]] } },
      { DOI: "10.1234/CORRECTION", title: ["Correction"], abstract: text, "update-to": [{ type: "correction" }] },
    ] } });
  };
  try {
    const signal = new AbortController().signal;
    const terms = ["person@example.org employee voice", "psychological safety", "employee voice"];
    assert.equal((await libraryExternalSources(false, terms, signal, transport)).web, "not_requested");
    assert.equal((await libraryExternalSources(true, terms.slice(0, 1), signal, transport)).web, "skipped");
    assert.equal(calls.length, 0);
    const result = await libraryExternalSources(true, terms, signal, transport);
    assert.equal(calls.length, 4);
    assert.ok(calls.every((call) => !call.href.includes("example.org")));
    assert.deepEqual([result.web, result.research], ["found", "found"]);
    assert.deepEqual(result.references.map((item) => [item.key, item.sourceType, item.url, item.text]), [
      ["W1", "live_web", "https://example.org/voice", text],
      ["W2", "research_abstract", "https://doi.org/10.1234/voice", text],
    ]);
    const failed = await libraryExternalSources(true, terms, signal, async (input, init) =>
      new URL(String(input)).host === "searx.test"
        ? new Response(null, { status: 503 })
        : transport(input, init)
    );
    assert.deepEqual([failed.web, failed.research], ["unavailable", "found"]);
    assert.equal(failed.references[0].key, "W1");
  } finally {
    if (prior === undefined) delete process.env.LIBRARY_SEARXNG_URL;
    else process.env.LIBRARY_SEARXNG_URL = prior;
  }
});
