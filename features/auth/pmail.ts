import { createHash, randomBytes, timingSafeEqual } from "node:crypto";

const PMAIL = "https://mail.principles.me";
export const PMAIL_FLOW_COOKIE = "__Host-principles-pmail";
const FLOW_SECONDS = 600;
const opaquePattern = /^[A-Za-z0-9_-]{43}(?![\s\S])/;

export function pmailSecret(): string | null {
  const value = process.env.PMAIL_SSO_SECRET?.trim();
  return value && /^[a-f0-9]{64}(?![\s\S])/.test(value) ? value : null;
}

function digest(value: string): string {
  return createHash("sha256").update(value, "ascii").digest("base64url");
}

function flowCookie(value: string, maxAge: number): string {
  return `${PMAIL_FLOW_COOKIE}=${value}; Path=/; Max-Age=${maxAge}; HttpOnly; Secure; SameSite=Lax`;
}

export function clearPmailFlow(): string {
  return flowCookie("", 0);
}

export function beginPmailFlow(): { url: URL; cookie: string } {
  const state = randomBytes(32).toString("base64url");
  const verifier = randomBytes(32).toString("base64url");
  const url = new URL("/principles/authorize", PMAIL);
  url.searchParams.set("state", state);
  url.searchParams.set("challenge", digest(verifier));
  return { url, cookie: flowCookie(`${state}.${verifier}`, FLOW_SECONDS) };
}

export function pmailVerifier(
  cookieHeader: string | null,
  returnedState: string | null,
): string | null {
  const cookies = cookieHeader?.split(";").map((entry) => entry.trim());
  const prefix = `${PMAIL_FLOW_COOKIE}=`;
  const matching = cookies?.filter((entry) => entry.startsWith(prefix));
  if (matching?.length !== 1 || !returnedState || !opaquePattern.test(returnedState)) return null;
  const parts = matching[0].slice(prefix.length).split(".");
  const [state, verifier] = parts;
  if (parts.length !== 2 || !opaquePattern.test(state) || !opaquePattern.test(verifier)) return null;
  return timingSafeEqual(Buffer.from(state), Buffer.from(returnedState)) ? verifier : null;
}

export async function exchangePmailCode(
  code: string,
  verifier: string,
  secret: string,
): Promise<{ subject: string; email: string } | null> {
  if (!opaquePattern.test(code) || !opaquePattern.test(verifier)) return null;
  const response = await fetch(new URL("/login/principles/exchange", PMAIL), {
    method: "POST",
    headers: { authorization: `Bearer ${secret}`, "content-type": "application/json" },
    body: JSON.stringify({ code, verifier }),
    cache: "no-store",
    redirect: "error",
    signal: AbortSignal.timeout(7000),
  });
  if (!response.ok) return null;
  const identity: { subject?: unknown; email?: unknown } | null = await response.json();
  if (!identity || typeof identity.subject !== "string" || !/^[1-9][0-9]{0,9}(?![\s\S])/.test(identity.subject)
      || typeof identity.email !== "string" || !/^[a-z0-9.!#$%&'*+/=?^_`{|}~-]{1,64}@principles\.me(?![\s\S])/.test(identity.email)) return null;
  return { subject: identity.subject, email: identity.email };
}
