import { cookies } from "next/headers";
import { redirect } from "next/navigation";
import { Suspense } from "react";
import { z } from "zod";
import { sessionContext } from "@/features/auth/repository";
import { SESSION_COOKIE } from "@/features/auth/session";
import { AppShell } from "@/features/shell/app-shell";
import { RouteLoading } from "@/features/ui/route-loading";
import { Principles } from "@/features/workbench/principles";
import { journalEntries, principlesWorkbench } from "@/features/workbench/repository";

type PageProps = { searchParams: Promise<{ from?: string | string[] }> };

async function Entry({ searchParams }: PageProps) {
  const token = (await cookies()).get(SESSION_COOKIE)?.value;
  const session = token ? await sessionContext(token) : null;
  if (!session) redirect("/");
  const origin = z.uuid().safeParse((await searchParams).from);
  const [workbench, entries] = await Promise.all([
    principlesWorkbench(session.workspace.id),
    origin.success ? journalEntries(session.workspace.id, origin.data) : [],
  ]);
  return <AppShell activeTab="principles" email={session.user.email} workspaceName={session.workspace.name}>
    <Principles {...workbench} origin={entries[0] ?? null} />
  </AppShell>;
}

export default function PrinciplesPage({ searchParams }: PageProps) {
  return <Suspense fallback={<RouteLoading />}><Entry searchParams={searchParams} /></Suspense>;
}
