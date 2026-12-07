import { z } from "zod";
import type { EvidenceReference } from "../contracts";
import { publicSearchQuery } from "../live-search-policy";
import { BraveSearchEvidenceProvider } from "./brave-search-provider";

const webResults = z.object({
  results: z.array(z.unknown()),
  unresponsive_engines: z.array(z.unknown()).optional(),
});
const webHit = z.object({
  url: z.string(), title: z.string(), content: z.string(),
});
const article = z.object({
  DOI: z.string().regex(/^10\.\d{4,9}\/\S+$/i),
  title: z.array(z.string()).min(1),
  abstract: z.string(),
  "container-title": z.array(z.string()).optional(),
  published: z.object({ "date-parts": z.array(z.array(z.number())) }).optional(),
  "update-to": z.array(z.object({ type: z.string().optional() })).optional(),
});
const researchResults = z.object({ message: z.object({ items: z.array(z.unknown()) }) });

function clean(value: string) {
  return value.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim();
}

function publicUrl(value: string) {
  try {
    const url = new URL(value);
    if (!["http:", "https:"].includes(url.protocol) || url.username || url.password) return null;
    url.hash = "";
    return url.href;
  } catch {
    return null;
  }
}

function reference(
  provider: "searxng" | "crossref", url: string, title: string, content: string,
  publishedAt: string | null = null, publication: string | null = null,
): EvidenceReference | null {
  if (!title || content.length < 50) return null;
  return {
    key: "W1", provider, url, title: title.slice(0, 400), text: content.slice(0, 2600),
    sourceType: provider === "crossref" ? "research_abstract" : "live_web",
    retrievedAt: new Date().toISOString(), publishedAt,
    positions: publication ? [publication.slice(0, 200)] : [],
    chunkId: null, datasetId: null, documentId: null, observedAt: null, score: null,
  };
}

async function getJson(url: URL, signal: AbortSignal, transport: typeof fetch) {
  const response = await transport(url, {
    headers: { accept: "application/json", "user-agent": "PrinciplesLibrary/1.0 (+https://principles.me)" },
    signal: AbortSignal.any([signal, AbortSignal.timeout(7000)]),
    redirect: "error",
    cache: "no-store",
  });
  if (!response.ok) throw new Error("External search failed");
  return response.json();
}

function searxEndpoint(value: string | undefined) {
  const endpoint = value?.trim();
  if (!endpoint) return null;
  try {
    const url = new URL(endpoint);
    if (!["https:", "http:"].includes(url.protocol) || url.username || url.password) return null;
    return url;
  } catch {
    return null;
  }
}

export function libraryWebSearchConfigured(
  env: Readonly<Record<string, string | undefined>> = process.env,
) {
  return Boolean(env.BRAVE_SEARCH_API_KEY?.trim() || searxEndpoint(env.LIBRARY_SEARXNG_URL));
}

async function searchWeb(query: string, signal: AbortSignal, transport: typeof fetch) {
  const url = searxEndpoint(process.env.LIBRARY_SEARXNG_URL);
  if (!url || process.env.BRAVE_SEARCH_API_KEY?.trim()) {
    try {
      const result = await new BraveSearchEvidenceProvider({ fetch: transport }).retrieve({ question: query }, signal);
      const references = result.references.flatMap((item) => {
        const url = item.url && publicUrl(item.url);
        return url ? [{ ...item, url }] : [];
      });
      if (references.length || !url) return references;
    } catch (error) {
      if (!url || signal.aborted) throw error;
    }
  }
  if (!url) throw new Error("External web search is unavailable");
  url.search = new URLSearchParams({ q: query, format: "json", language: "en", categories: "general" }).toString();
  const payload = webResults.parse(await getJson(url, signal, transport));
  if (!payload.results.length && payload.unresponsive_engines?.length) throw new Error("Web engines unavailable");
  return payload.results.slice(0, 12).flatMap((raw) => {
    const hit = webHit.safeParse(raw);
    if (!hit.success) return [];
    const url = publicUrl(hit.data.url);
    const item = url && reference("searxng", url, clean(hit.data.title), clean(hit.data.content));
    return item ? [item] : [];
  });
}

async function searchResearch(query: string, signal: AbortSignal, transport: typeof fetch) {
  const url = new URL("https://api.crossref.org/works");
  url.search = new URLSearchParams({
    "query.bibliographic": query, filter: "has-abstract:true,type:journal-article", rows: "5",
    select: "DOI,title,abstract,container-title,published,update-to",
  }).toString();
  const payload = researchResults.parse(await getJson(url, signal, transport));
  return payload.message.items.slice(0, 5).flatMap((raw) => {
    const hit = article.safeParse(raw);
    if (!hit.success || hit.data["update-to"]?.length) return [];
    const data = hit.data;
    const doi = data.DOI.toLowerCase();
    const url = "https://doi.org/" + doi.split("/").map(encodeURIComponent).join("/");
    const year = data.published?.["date-parts"][0]?.[0];
    const item = reference("crossref", url, clean(data.title[0]), clean(data.abstract),
      year ? String(year) : null, data["container-title"]?.[0] ? clean(data["container-title"][0]) : null);
    return item ? [item] : [];
  });
}

type SearchStatus = "not_requested" | "skipped" | "unavailable" | "no_results" | "found";

async function collect(
  queries: string[], signal: AbortSignal, transport: typeof fetch,
  search: typeof searchWeb, limit: number,
): Promise<{ status: SearchStatus; references: EvidenceReference[] }> {
  const results = await Promise.allSettled(queries.map((query) => search(query, signal, transport)));
  signal.throwIfAborted();
  const unique = new Map<string | null, EvidenceReference>();
  for (let rank = 0; rank < limit; rank++) {
    for (const result of results) {
      if (result.status !== "fulfilled") continue;
      const item = result.value[rank];
      if (item && !unique.has(item.url)) unique.set(item.url, item);
    }
  }
  const references = [...unique.values()].slice(0, limit);
  const status = references.length ? "found" : results.some((item) => item.status === "fulfilled") ? "no_results" : "unavailable";
  return { status, references };
}

export async function libraryExternalSources(
  requested: boolean, terms: string[], signal: AbortSignal, transport: typeof fetch = fetch,
) {
  const queries = [...new Set(terms.map(publicSearchQuery)
    .filter((query) => query && !/[@<>]|:\/\/|\b(?:site|inurl|filetype|intitle):/i.test(query)))].slice(0, 2);
  if (!requested || !queries.length) {
    const status: SearchStatus = requested ? "skipped" : "not_requested";
    return { web: status, research: status, references: [] as EvidenceReference[] };
  }
  const [web, research] = await Promise.all([
    collect(queries, signal, transport, searchWeb, 4),
    collect(queries, signal, transport, searchResearch, 5),
  ]);
  return {
    web: web.status, research: research.status,
    references: [...web.references, ...research.references].map((item, index) => ({ ...item, key: `W${index + 1}` })),
  };
}
