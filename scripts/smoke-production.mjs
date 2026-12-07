#!/usr/bin/env node

const baseUrl = (process.argv[2] || process.env.SMOKE_BASE_URL || "").replace(/\/$/, "");
if (!baseUrl) {
  throw new Error("Base URL is required.");
}

const controller = new AbortController();
const timeout = setTimeout(
  () => controller.abort(new DOMException("Smoke timed out", "TimeoutError")),
  150_000
);

function post(path, cookie, payload) {
  return fetch(baseUrl + path, {
    body: JSON.stringify(payload),
    headers: {
      ...(cookie ? { cookie } : {}),
      "content-type": "application/json",
    },
    method: "POST",
    signal: controller.signal,
  });
}

function ask(cookie) {
  return post("/api/ask", cookie, {
    question: "Summarize what the knowledge base says about making better decisions.",
  });
}

function askLibrary(cookie) {
  return post("/api/library", cookie, {
    query: "What can I do to make better decisions when the outcome is uncertain?",
    locale: "en",
    includeExternal: false,
  });
}

try {
  const health = await fetch(`${baseUrl}/api/health`, {
    cache: "no-store",
    signal: controller.signal,
  });
  if (!health.ok) {
    throw new Error(`Health smoke returned HTTP ${health.status}.`);
  }

  const unauthenticated = await ask("");
  if (unauthenticated.status !== 401) {
    throw new Error(
      `Unauthenticated ask returned ${unauthenticated.status}; expected 401.`
    );
  }
  const unauthenticatedLibrary = await askLibrary("");
  if (unauthenticatedLibrary.status !== 401) {
    throw new Error(`Unauthenticated Library returned ${unauthenticatedLibrary.status}; expected 401.`);
  }
  console.log("AUTH_BOUNDARY_SMOKE=1");

  if (process.env.PMAIL_SSO_SECRET) {
    const options = { redirect: "manual", signal: controller.signal };
    const start = await fetch(`${baseUrl}/api/auth/pmail/start`, options);
    const authorization = new URL(start.headers.get("location") ?? "/", baseUrl);
    const flowCookie = start.headers.get("set-cookie") ?? "";
    if (start.status !== 303 || authorization.origin !== "https://mail.principles.me"
        || authorization.pathname !== "/principles/authorize" || !flowCookie.startsWith("__Host-principles-pmail=")
        || !flowCookie.includes("HttpOnly; Secure")) {
      throw new Error("Pmail sign-in smoke did not issue a secure authorization flow.");
    }
    const rejected = await fetch(`${baseUrl}/api/auth/pmail/callback?code=invalid&state=invalid`, options);
    if (rejected.status !== 303 || rejected.headers.get("location") !== "/?pmail=failed"
        || (rejected.headers.get("set-cookie") ?? "").includes("principles_session=")) {
      throw new Error("Pmail callback smoke did not reject an unsolicited code.");
    }
    console.log("PMAIL_SSO_BOUNDARY_SMOKE=1");
  }

  const email = process.env.SMOKE_EMAIL?.trim();
  const password = process.env.SMOKE_PASSWORD;
  if (!email || !password) {
    throw new Error("SMOKE_EMAIL and SMOKE_PASSWORD are required for production smoke.");
  }

  const signin = await fetch(`${baseUrl}/api/auth/signin`, {
    body: JSON.stringify({ email, password }),
    headers: { "content-type": "application/json" },
    method: "POST",
    signal: controller.signal,
  });
  if (!signin.ok) {
    throw new Error(`Smoke sign in returned HTTP ${signin.status}.`);
  }
  const setCookie = signin.headers.get("set-cookie") || "";
  const cookie = setCookie.split(";")[0];
  if (!cookie.includes("principles_session=")) {
    throw new Error("Smoke sign in did not return a session cookie.");
  }

  const catalog = await fetch(`${baseUrl}/api/library`, {
    headers: { cookie }, cache: "no-store", signal: controller.signal,
  });
  const books = catalog.ok ? (await catalog.json()).books : null;
  if (!Array.isArray(books) || !books.some((title) => typeof title === "string" && title.trim())) {
    throw new Error("Could not read a nonempty shared Library catalog.");
  }
  for (const path of ["/knowledge", "/reflection", "/principles", "/practice", "/practice?mode=pair"]) {
    const page = await fetch(baseUrl + path, { headers: { cookie }, signal: controller.signal, redirect: "error" });
    if (!page.ok) throw new Error(`Workspace page ${path} returned ${page.status}.`);
    await page.arrayBuffer();
  }
  console.log("WORKBENCH_PAGES_SMOKE=1");

  const libraryAnswer = await askLibrary(cookie);
  if (!libraryAnswer.ok) {
    throw new Error(`Shared Library answer returned HTTP ${libraryAnswer.status}.`);
  }
  const { answer, references } = await libraryAnswer.json();
  const bookKeys = new Set((Array.isArray(references) ? references : [])
    .filter((ref) => ref?.sourceType === "shared_library" && typeof ref.key === "string" &&
      typeof ref.snippet === "string" && ref.snippet.trim())
    .map((ref) => ref.key));
  if (typeof answer?.summary !== "string" || !answer.summary.trim() ||
    !Array.isArray(answer.points) || !answer.points.some((point) =>
      Array.isArray(point?.sources) && point.sources.some((key) => bookKeys.has(key)))) {
    throw new Error("Shared Library smoke did not return a cited book answer.");
  }
  console.log("SHARED_LIBRARY_ANSWER_SMOKE=1");

  const response = await ask(cookie);
  if (!response.ok) {
    throw new Error(`Authenticated ask smoke returned HTTP ${response.status}.`);
  }
  const contentType = response.headers.get("content-type") || "";
  if (!contentType.includes("application/x-ndjson")) {
    throw new Error(`Unexpected content type: ${contentType || "missing"}.`);
  }

  const body = await response.text();
  const events = body
    .split(/\r?\n/)
    .filter(Boolean)
    .map((row) => JSON.parse(row));
  const error = events.find((event) => event.type === "error");
  if (error) {
    throw new Error(`Ask smoke failed with ${error.code || "unknown_error"}.`);
  }
  const sources = events.find((event) => event.type === "sources");
  if (!sources) {
    throw new Error("Ask smoke did not emit a sources event.");
  }
  const libraryEnabled = (await health.json()).checks?.libraryConfigured;
  if (libraryEnabled) {
    if (sources.private !== "ok") {
      throw new Error(`Private RAG retrieval was ${sources.private || "missing"}.`);
    }
    if (!sources.references?.some((reference) => reference.sourceType === "shared_library")) {
      throw new Error("Ask smoke did not return a private RAG source.");
    }
  }
  if (!events.some((event) => event.type === "token" && event.token)) {
    throw new Error("Ask smoke did not emit answer content.");
  }
  if (events.at(-1)?.type !== "done") {
    throw new Error("Ask smoke did not terminate with done.");
  }
  console.log(`AUTHENTICATED_QA_SMOKE=1 events=${events.length}`);
} finally {
  clearTimeout(timeout);
}
