import { beginPmailFlow, pmailSecret } from "@/features/auth/pmail";

export function GET(): Response {
  if (!pmailSecret()) return new Response(null, { status: 404 });
  const { url, cookie } = beginPmailFlow();
  return new Response(null, {
    status: 303,
    headers: { location: url.href, "set-cookie": cookie, "cache-control": "no-store", "referrer-policy": "no-referrer" },
  });
}
