import { cookies } from "next/headers";
import { Suspense } from "react";
import { AuthScreen } from "@/features/auth/auth-screen";
import { pmailSecret } from "@/features/auth/pmail";
import { sessionContext, signupAvailable } from "@/features/auth/repository";
import { SESSION_COOKIE } from "@/features/auth/session";
import PracticeStudio from "@/features/practice/practice-studio";
import { AppShell } from "@/features/shell/app-shell";
import { RouteLoading } from "@/features/ui/route-loading";

type EntryProps = { searchParams: Promise<{ pmail?: string | string[] }> };

async function WorkspaceEntry({ searchParams }: EntryProps) {
  const cookieStore = await cookies();
  const token = cookieStore.get(SESSION_COOKIE)?.value;
  const session = token ? await sessionContext(token) : null;

  if (!session) {
    const { pmail } = await searchParams;
    return <AuthScreen signupAvailable={await signupAvailable()} pmailEnabled={Boolean(pmailSecret())}
      pmailStatus={pmail === "link" || pmail === "failed" ? pmail : undefined} />;
  }

  return (
    <AppShell
      activeTab="practice"
      email={session.user.email}
      workspaceName={session.workspace.name}
    >
      <PracticeStudio />
    </AppShell>
  );
}

export default function HomePage({ searchParams }: EntryProps) {
  return (
    <Suspense fallback={<RouteLoading />}>
      <WorkspaceEntry searchParams={searchParams} />
    </Suspense>
  );
}
