import { z } from "zod";
import {
  assertTrustedOrigin,
  UntrustedOriginError,
} from "@/features/auth/origin";
import { optionalSession } from "@/features/auth/session";
import { answerFromLibrary } from "@/features/evidence/library-answer";
import { sharedLibrary } from "@/features/evidence/providers/anythingllm-library";
import { AiProviderError } from "@/lib/ai/providers/provider-error";
import { db } from "@/lib/db/client";
import {
  consumeRateLimit,
  workspaceRateScope,
} from "@/features/security/rate-limit";

function json(data: unknown, status = 200) {
  return Response.json(data, {
    status,
    headers: { "cache-control": "no-store" },
  });
}

export async function GET(request: Request) {
  const session = await optionalSession(request);
  if (!session)
    return json({ error: "unauthorized" }, 401);
  try {
    const library = sharedLibrary();
    if (!library) return json({ error: "disabled" }, 503);
    return json({ books: await library.books(request.signal) });
  } catch {
    return json({ error: "unavailable" }, 503);
  }
}

const search = z.object({
  query: z.string().trim().min(1).max(1000),
  locale: z.enum(["vi", "en"]).default("vi"),
  includeExternal: z.boolean().default(false),
}).strict();
export async function POST(request: Request) {
  try {
    assertTrustedOrigin(request);
  } catch (error) {
    if (error instanceof UntrustedOriginError)
      return json({ error: "origin" }, 403);
    throw error;
  }
  const session = await optionalSession(request);
  if (!session) return json({ error: "unauthorized" }, 401);
  const parsed = search.safeParse(await request.json().catch(() => null));
  if (!parsed.success) return json({ error: "query" }, 400);
  const quota = await consumeRateLimit({
    action: "library.search",
    scopeKey: workspaceRateScope(session.workspace.id),
    windowSeconds: 3600,
    limit: Number(process.env.ASK_RATE_LIMIT_PER_HOUR || 30),
  });
  if (!quota.allowed) return json({ error: "limit" }, 429);
  try {
    const library = sharedLibrary();
    if (!library) return json({ error: "disabled" }, 503);
    const owner = process.env.LIBRARY_CHATGPT_OWNER_EMAIL?.trim().toLowerCase();
    const useChatGptPlan = Boolean(owner && session.user.email.toLowerCase() === owner &&
      (await db()`SELECT 1 FROM users WHERE id = ${session.user.id} AND email_verified_at IS NOT NULL`).length);
    return json(await answerFromLibrary(library, parsed.data.query, parsed.data.locale, request.signal, useChatGptPlan, parsed.data.includeExternal));
  } catch (error) {
    if (error instanceof AiProviderError && error.code === "usage_limit") {
      return json({ error: "limit" }, 429);
    }
    return json({ error: "unavailable" }, 503);
  }
}
