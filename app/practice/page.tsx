import Link from "next/link";
import { cookies } from "next/headers";
import { redirect } from "next/navigation";
import { Suspense } from "react";
import { sessionContext } from "@/features/auth/repository";
import { SESSION_COOKIE } from "@/features/auth/session";
import { T } from "@/features/i18n/locale";
import PracticeStudio from "@/features/practice/practice-studio";
import styles from "@/features/practice/studio.module.css";
import { AppShell } from "@/features/shell/app-shell";
import { Practice } from "@/features/team-practice/practice";
import { practiceState } from "@/features/team-practice/repository";
import { RouteLoading } from "@/features/ui/route-loading";

type PageProps = { searchParams: Promise<{ mode?: string | string[] }> };

async function Entry({ searchParams }: PageProps) {
  const token = (await cookies()).get(SESSION_COOKIE)?.value;
  const session = token ? await sessionContext(token) : null;
  if (!session) redirect("/");
  const paired = (await searchParams).mode === "pair";
  return <AppShell activeTab="practice" email={session.user.email} workspaceName={session.workspace.name}>
    <section className={styles.practiceModes}>
      <div className={styles.subnav}>
        <Link href="/practice" aria-current={!paired ? "page" : undefined}><T>Solo practice</T></Link>
        <Link href="/practice?mode=pair" aria-current={paired ? "page" : undefined}><T>Team practice</T></Link>
      </div>
    </section>
    {paired ? <Practice {...await practiceState(session.user.id)} /> : <PracticeStudio />}
  </AppShell>;
}

export default function PracticePage({ searchParams }: PageProps) {
  return <Suspense fallback={<RouteLoading />}><Entry searchParams={searchParams} /></Suspense>;
}
