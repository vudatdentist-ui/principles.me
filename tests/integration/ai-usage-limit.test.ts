import assert from "node:assert/strict";
import test from "node:test";
import { DeepSeekProvider } from "../../lib/ai/providers/deepseek-provider";
import { OpenAIResponsesProvider } from "../../lib/ai/providers/openai-responses-provider";
import { AiProviderError } from "../../lib/ai/providers/provider-error";
import { closeDatabaseForTests, db } from "../../lib/db/client";

test("AI transport shares daily route limits across instances and blocks before calling upstream", async () => {
  const responsesLimit = process.env.AI_DAILY_RESPONSES_CALLS;
  const deepseekLimit = process.env.AI_DAILY_DEEPSEEK_CALLS;
  const request = { messages: [{ role: "user" as const, content: "Fixture" }] };
  const upstream: typeof fetch = async () => new Response(null, { status: 503 });
  const deniesFor = (code: AiProviderError["code"]) =>
    (error: unknown) => error instanceof AiProviderError && error.code === code;

  try {
    await db()`DELETE FROM rate_limit_buckets WHERE scope_key = 'application:principles'`;
    process.env.AI_DAILY_RESPONSES_CALLS = "1";
    process.env.AI_DAILY_DEEPSEEK_CALLS = "1";

    const results = await Promise.allSettled(
      ["litellm", "library-openai"].map((providerId) =>
        new OpenAIResponsesProvider({ apiKey: "fixture", fetch: upstream, providerId })
          .generateText(request),
      ),
    );
    const codes = results.map((result) =>
      result.status === "rejected" && result.reason instanceof AiProviderError
        ? result.reason.code
        : "unexpected",
    );
    assert.deepEqual(codes.sort(), ["provider_error", "usage_limit"]);

    const deepseek = new DeepSeekProvider({ apiKey: "fixture", fetch: upstream });
    await assert.rejects(deepseek.generateText(request), deniesFor("provider_error"));
    await assert.rejects(deepseek.generateText(request), deniesFor("usage_limit"));
  } finally {
    if (responsesLimit === undefined) delete process.env.AI_DAILY_RESPONSES_CALLS;
    else process.env.AI_DAILY_RESPONSES_CALLS = responsesLimit;
    if (deepseekLimit === undefined) delete process.env.AI_DAILY_DEEPSEEK_CALLS;
    else process.env.AI_DAILY_DEEPSEEK_CALLS = deepseekLimit;
    await closeDatabaseForTests();
  }
});
