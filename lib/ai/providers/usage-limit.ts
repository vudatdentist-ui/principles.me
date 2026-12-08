import { consumeRateLimit } from "@/features/security/rate-limit";
import { AiProviderError } from "./provider-error";

type Upstream = "responses" | "deepseek";

export async function reserveAiCall(upstream: Upstream, providerId: string): Promise<void> {
  const configured =
    upstream === "deepseek"
      ? process.env.AI_DAILY_DEEPSEEK_CALLS
      : process.env.AI_DAILY_RESPONSES_CALLS;
  if (configured === undefined && process.env.NODE_ENV !== "production") return;

  const limit = configured === undefined ? (upstream === "deepseek" ? 100 : 300) : Number(configured);
  if (!Number.isSafeInteger(limit) || limit < 0) {
    throw new AiProviderError("AI usage limit is misconfigured.", {
      code: "usage_limit",
      providerId,
      retryable: false,
    });
  }

  const quota = await consumeRateLimit({
    action: `ai.upstream.${upstream}`,
    limit,
    scopeKey: "application:principles",
    windowSeconds: 86_400,
  });
  if (!quota.allowed) {
    throw new AiProviderError("Daily AI usage limit reached.", {
      code: "usage_limit",
      providerId,
      retryable: false,
      status: 429,
    });
  }
}
