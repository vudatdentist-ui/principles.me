#!/usr/bin/env node

// Operator probe. Use the application's configured credential; never print it,
// provider output, or an arbitrary error body.
function report(result) {
  console.log(JSON.stringify(result));
  process.exitCode = result.status === "ready" ? 0 : 1;
}

async function probe() {
  const base = process.env.LITELLM_BASE_URL?.trim();
  const key = process.env.LITELLM_API_KEY?.trim();
  const model = process.env.LITELLM_MODEL?.trim();
  if (!base || !key || !model) return { status: "unconfigured" };

  let url;
  try {
    url = new URL(base);
  } catch {
    return { status: "invalid_endpoint" };
  }
  if (!["http:", "https:"].includes(url.protocol)
      || url.username || url.password || url.search || url.hash) {
    return { status: "invalid_endpoint" };
  }

  const started = performance.now();
  url.pathname = `${url.pathname.replace(/\/+$/, "")}/responses`;
  const response = await fetch(url, {
    method: "POST",
    redirect: "error",
    signal: AbortSignal.timeout(45_000),
    headers: { authorization: `Bearer ${key}`, "content-type": "application/json" },
    body: JSON.stringify({
      model,
      instructions: 'Return JSON only with one boolean field named "ok" set to true.',
      input: [{ role: "user", content: "This is a synthetic service check." }],
      max_output_tokens: 1024,
      reasoning: { effort: process.env.LITELLM_REASONING_EFFORT?.trim() || "high" },
      text: { format: { type: "json_object" } },
      stream: false,
    }),
  });
  const result = { httpStatus: response.status, elapsedMs: Math.round(performance.now() - started) };
  if (!response.ok) {
    await response.body?.cancel();
    return { ...result, status: "upstream_http_error" };
  }

  try {
    const body = await response.json();
    const parts = Array.isArray(body?.output)
      ? body.output.flatMap((part) => part?.type === "message" && Array.isArray(part.content)
        ? part.content : [])
      : [];
    const text = parts
      .filter((part) => part?.type === "output_text" && typeof part.text === "string")
      .map((part) => part.text).join("");
    if (JSON.parse(text)?.ok === true) return { ...result, status: "ready" };
  } catch {
    // Error bodies and model output are untrusted and are never printed.
  }
  return { ...result, status: "invalid_response" };
}

try {
  report(await probe());
} catch (error) {
  report({ status: error?.name === "TimeoutError" ? "timeout" : "transport_error" });
}
