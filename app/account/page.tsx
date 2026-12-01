import { cookies } from "next/headers";
import { redirect } from "next/navigation";
import { Suspense } from "react";
import { AccountControls } from "@/features/account/account-controls";
import { pmailSecret } from "@/features/auth/pmail";
import { sessionContext } from "@/features/auth/repository";
import { SESSION_COOKIE } from "@/features/auth/session";
import { AppShell } from "@/features/shell/app-shell";
import { T } from "@/features/i18n/locale";
import { RouteLoading } from "@/features/ui/route-loading";

type AccountProps = { searchParams: Promise<{ pmail?: string | string[] }> };

async function AccountEntry({ searchParams }: AccountProps) {
  const cookieStore = await cookies();
  const token = cookieStore.get(SESSION_COOKIE)?.value;
  const session = token ? await sessionContext(token) : null;
  if (!session) redirect("/");
  const { pmail } = await searchParams;

  return (
    <AppShell email={session.user.email} workspaceName={session.workspace.name}>
      <AccountControls email={session.user.email} />
      {pmailSecret() && session.user.email.toLowerCase().endsWith("@principles.me") ? (
        <section aria-label="Pmail">
          <a href="/api/auth/pmail/start"><T>Link Pmail account</T></a>
          {pmail === "linked" ? <p role="status"><T>Pmail is linked to this account.</T></p> : null}
          {pmail === "failed" ? <p role="alert"><T>Could not link Pmail. Sign in with the same email address.</T></p> : null}
        </section>
      ) : null}
    </AppShell>
  );
}

export default function AccountPage({ searchParams }: AccountProps) {
  return (
    <Suspense fallback={<RouteLoading />}>
      <AccountEntry searchParams={searchParams} />
    </Suspense>
  );
}
