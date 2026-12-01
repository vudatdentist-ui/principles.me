import { createHash, randomUUID } from "node:crypto";
import { db } from "@/lib/db/client";
import type { SharedLibrary } from "./providers/anythingllm-library";

export const maxBookBytes = 20 * 1024 * 1024;

export function canImportBooks(email: string) {
  return (process.env.LIBRARY_IMPORT_EMAILS ?? "").split(",")
    .some((address) => address.trim().toLowerCase() === email.toLowerCase());
}

export async function importBook(library: SharedLibrary, file: File, filename: string) {
  const bytes = await file.arrayBuffer();
  const digest = createHash("sha256").update(new Uint8Array(bytes)).digest("hex");
  const claim = randomUUID();
  const sql = db();
  const [job] = await sql`
    INSERT INTO library_imports (digest, claim_id, claim_until)
    VALUES (${digest}, ${claim}, now() + interval '6 minutes')
    ON CONFLICT (digest) DO UPDATE SET claim_id = EXCLUDED.claim_id, claim_until = EXCLUDED.claim_until
    WHERE library_imports.indexed_at IS NULL
      AND (library_imports.claim_until IS NULL OR library_imports.claim_until < now())
    RETURNING locations
  `;
  if (!job) {
    const [existing] = await sql`SELECT indexed_at FROM library_imports WHERE digest = ${digest}`;
    return existing?.indexed_at ? "already-indexed" : "in-progress";
  }
  try {
    const locations = (job.locations as string[] | null) ?? await library.upload(file, filename);
    await sql`UPDATE library_imports SET locations = ${sql.array(locations)} WHERE digest = ${digest} AND claim_id = ${claim}`;
    await library.index(locations);
    await sql`UPDATE library_imports SET indexed_at = now() WHERE digest = ${digest} AND claim_id = ${claim}`;
    return "indexed";
  } finally {
    await sql`UPDATE library_imports SET claim_until = NULL, claim_id = NULL WHERE digest = ${digest} AND claim_id = ${claim}`;
  }
}
