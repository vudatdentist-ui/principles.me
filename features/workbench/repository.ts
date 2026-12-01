import { persistManualPrinciple } from "@/features/people/principle-persistence";
import { db } from "@/lib/db/client";
import type { Decision, Entry, Principle, PrincipleVersion, WorkbenchAction } from "./contracts";

export async function journalEntries(workspace: string, id?: string): Promise<Entry[]> {
  const sql = db();
  const rows = await sql<Entry[]>`
    SELECT id, xmin::text AS version, kind, body, lesson, created_at AS "createdAt"
    FROM journal_entries WHERE workspace_id = ${workspace}
    ${id ? sql`AND id = ${id}` : sql``}
    ORDER BY created_at DESC, id
  `;
  return [...rows];
}

export async function principlesWorkbench(workspace: string) {
  const sql = db();
  const [principles, versions, decisions] = await Promise.all([
    sql<Principle[]>`
      SELECT id, xmin::text AS version, trigger, rule, rationale, lifecycle_state AS "lifecycleState", origin_journal_entry_id AS origin
      FROM principles WHERE workspace_id = ${workspace} AND acceptance_state IN ('accepted', 'revised')
      ORDER BY (lifecycle_state = 'retired'), updated_at DESC, id
    `,
    sql<PrincipleVersion[]>`
      SELECT id, principle_id AS "principleId", previous_trigger AS "previousTrigger", previous_rule AS "previousRule",
        previous_rationale AS "previousRationale", revised_trigger AS "revisedTrigger", revised_rule AS "revisedRule",
        revised_rationale AS "revisedRationale", previous_state AS "previousState", revised_state AS "revisedState",
        reason, created_at AS "createdAt"
      FROM principle_versions WHERE workspace_id = ${workspace} ORDER BY created_at DESC, id
    `,
    sql<Decision[]>`
      SELECT id, principle_id AS "principleId", principle_trigger AS trigger, principle_rule AS rule,
        situation, expected, outcome, adherence, created_at AS "createdAt", reviewed_at AS "reviewedAt"
      FROM decision_entries WHERE workspace_id = ${workspace} ORDER BY created_at DESC, id
    `,
  ]);
  return { principles: [...principles], versions: [...versions], decisions: [...decisions] };
}

export async function writeWorkbench(action: WorkbenchAction, workspace: string, user: string) {
  const sql = db();
  switch (action.action) {
    case "journal-create": {
      const [created] = await sql`
        INSERT INTO journal_entries(workspace_id, kind, body, lesson)
        VALUES (${workspace}, ${action.kind}, ${action.body}, ${action.lesson || null}) RETURNING id
      `;
      return String(created.id);
    }
    case "journal-update": {
      const [updated] = await sql`
        UPDATE journal_entries SET kind = ${action.kind}, body = ${action.body}, lesson = ${action.lesson || null}, updated_at = now()
        WHERE id = ${action.id} AND workspace_id = ${workspace} AND xmin::text = ${action.version} RETURNING id
      `;
      return updated ? action.id : null;
    }
    case "journal-delete": {
      const [deleted] = await sql`
        DELETE FROM journal_entries WHERE id = ${action.id} AND workspace_id = ${workspace}
          AND xmin::text = ${action.version} RETURNING id
      `;
      return deleted ? action.id : null;
    }
    case "principle-create":
    case "principle-add": {
      if (action.origin && !(await journalEntries(workspace, action.origin)).length) return null;
      const fields = action.action === "principle-add"
        ? { trigger: action.title, rule: action.title, rationale: action.description }
        : { trigger: action.trigger, rule: action.rule, rationale: action.rationale };
      return (await persistManualPrinciple({
        ...fields, originJournalEntryId: action.origin,
        workspaceId: workspace, userId: user,
      })).id;
    }
    case "principle-revise":
    case "principle-edit":
      return sql.begin(async (transaction) => {
        const [previous] = await transaction`
          SELECT trigger, rule, rationale, lifecycle_state FROM principles
          WHERE workspace_id = ${workspace} AND id = ${action.id} AND xmin::text = ${action.version}
            AND acceptance_state IN ('accepted', 'revised') FOR UPDATE
        `;
        if (!previous) return null;
        const { trigger, rule, rationale, state, reason } = action.action === "principle-edit" ? {
          trigger: previous.trigger === previous.rule ? action.title : String(previous.trigger),
          rule: action.title, rationale: action.description, state: String(previous.lifecycle_state), reason: "",
        } : action;
        await transaction`
          INSERT INTO principle_versions (workspace_id, principle_id, previous_trigger, previous_rule,
            previous_rationale, previous_state, revised_trigger, revised_rule, revised_rationale, revised_state, reason)
          VALUES (${workspace}, ${action.id}, ${String(previous.trigger)}, ${String(previous.rule)},
            ${previous.rationale as string | null}, ${String(previous.lifecycle_state)}, ${trigger}, ${rule},
            ${rationale || null}, ${state}, ${reason})
        `;
        await transaction`
          UPDATE principles SET trigger = ${trigger}, rule = ${rule}, rationale = ${rationale || null},
            lifecycle_state = ${state}, acceptance_state = 'revised', updated_at = now()
          WHERE workspace_id = ${workspace} AND id = ${action.id}
        `;
        return action.id;
      });
    case "decision-create": {
      const [created] = await sql`
        INSERT INTO decision_entries (workspace_id, principle_id, principle_trigger, principle_rule, situation, expected)
        SELECT workspace_id, id, trigger, rule, ${action.situation}, ${action.expected}
        FROM principles WHERE workspace_id = ${workspace} AND id = ${action.principleId}
          AND acceptance_state IN ('accepted', 'revised') AND lifecycle_state <> 'retired'
        RETURNING id
      `;
      return created ? String(created.id) : null;
    }
    case "decision-review": {
      const [reviewed] = await sql`
        UPDATE decision_entries SET outcome = ${action.outcome}, adherence = ${action.adherence}, reviewed_at = now()
        WHERE workspace_id = ${workspace} AND id = ${action.id} AND reviewed_at IS NULL RETURNING id
      `;
      return reviewed ? action.id : null;
    }
  }
}
