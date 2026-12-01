import { cookies } from "next/headers";
import { redirect } from "next/navigation";
import { Suspense } from "react";
import { sessionContext } from "@/features/auth/repository";
import { SESSION_COOKIE } from "@/features/auth/session";
import { AppShell } from "@/features/shell/app-shell";
import { RouteLoading } from "@/features/ui/route-loading";
import { Reflection } from "@/features/workbench/reflection";
import { journalEntries } from "@/features/workbench/repository";

async function Entry() {
  const token = (await cookies()).get(SESSION_COOKIE)?.value;
  const session = token ? await sessionContext(token) : null;
  if (!session) redirect("/");
  return <AppShell activeTab="reflection" email={session.user.email} workspaceName={session.workspace.name}>
    <Reflection entries={await journalEntries(session.workspace.id)} />
  </AppShell>;
}

export default function ReflectionPage() {
  return <Suspense fallback={<RouteLoading />}><Entry /></Suspense>;
}
