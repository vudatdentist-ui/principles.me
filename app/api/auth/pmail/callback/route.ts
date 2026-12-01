import { connection } from "next/server";
import { clearPmailFlow, exchangePmailCode, pmailSecret, pmailVerifier } from "@/features/auth/pmail";
import { createPmailSession } from "@/features/auth/repository";
import { optionalSession, PMAIL_SESSION_SECONDS, sessionCookie } from "@/features/auth/session";

function finish(path: string, session?: string): Response {
  const headers = new Headers({ location: path, "cache-control": "no-store", "referrer-policy": "no-referrer" });
  headers.append("set-cookie", clearPmailFlow());
  if (session) headers.append("set-cookie", sessionCookie(session, PMAIL_SESSION_SECONDS));
  return new Response(null, { status: 303, headers });
}

export async function GET(request: Request): Promise<Response> {
  await connection();
  const secret = pmailSecret();
  if (!secret) return new Response(null, { status: 404 });
  const values = new URL(request.url).searchParams;
  const verifier = pmailVerifier(request.headers.get("cookie"), values.get("state"));
  const code = values.get("code");
  if (!verifier || !code) return finish("/?pmail=failed");

  try {
    const identity = await exchangePmailCode(code, verifier, secret);
    if (!identity) return finish("/?pmail=failed");
    const current = await optionalSession(request);
    const result = await createPmailSession(identity, current?.user.id ?? null, PMAIL_SESSION_SECONDS);
    if (result === "link-required") return finish("/?pmail=link");
    if (!result) return finish(current ? "/account?pmail=failed" : "/?pmail=failed");
    return finish(current ? "/account?pmail=linked" : "/", result.token);
  } catch {
    console.error(JSON.stringify({ event: "auth_pmail_signin_failed" }));
    return finish("/?pmail=failed");
  }
}
