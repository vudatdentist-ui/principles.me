import { canImportBooks, importBook, maxBookBytes } from "@/features/evidence/library-import";
import { sharedLibrary } from "@/features/evidence/providers/anythingllm-library";
import { peopleApiError, quotaResponse, requirePeopleMutation } from "@/features/people/api";
import { consumeRateLimit, workspaceRateScope } from "@/features/security/rate-limit";
import { db } from "@/lib/db/client";

export async function POST(request: Request): Promise<Response> {
  try {
    const { user, workspace } = await requirePeopleMutation(request);
    if (!canImportBooks(user.email)) return Response.json({ error: "forbidden" }, { status: 403 });
    const [verified] = await db()`SELECT 1 FROM users WHERE id = ${user.id} AND email_verified_at IS NOT NULL`;
    if (!verified) return Response.json({ error: "verify-email" }, { status: 403 });
    const length = Number(request.headers.get("content-length"));
    if (!Number.isSafeInteger(length) || length <= 0 || length > maxBookBytes + 128 * 1024) {
      return Response.json({ error: "size" }, { status: 413 });
    }
    const body = await request.formData().catch(() => null);
    const file = body?.get("book");
    if (!(file instanceof File) || file.size < 1 || file.size > maxBookBytes ||
        !/^[\p{L}\p{N}][\p{L}\p{N} ._()-]{0,159}\.(pdf|txt|md)$/iu.test(file.name)) {
      return Response.json({ error: "file" }, { status: 400 });
    }
    const quota = await consumeRateLimit({
      action: "library.import", scopeKey: workspaceRateScope(workspace.id), windowSeconds: 3600, limit: 12,
    });
    if (!quota.allowed) return quotaResponse(quota.retryAfterSeconds);
    const library = sharedLibrary();
    if (!library) return Response.json({ error: "unavailable" }, { status: 503 });
    const status = await importBook(library, file, file.name.normalize("NFC"));
    return Response.json({ status }, { status: status === "in-progress" ? 409 : 200 });
  } catch (error) {
    return peopleApiError(error, "Book import could not finish.");
  }
}
