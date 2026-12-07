import { db } from "@/lib/db/client";

export type ProductEvent = {
  eventType: string;
  happenedAt: string;
  workspaceId: string;
};

export type ProductInsights = {
  activationRate: number | null;
  activatedWorkspaces: number;
  fullLearningLoops: number;
  learningLoopRate: number | null;
  medianSecondsToFirstProblem: number | null;
  newWorkspaces: number;
  period: { from: string; to: string };
  reflectionReturnRate: number | null;
  repeatReflectionWorkspaces: number;
  stageReach: Record<string, number>;
  workspacesObserved: number;
  workspacesWithOutcomeReview: number;
  workspacesWithReflection: number;
};

const STAGES: ReadonlyArray<readonly [string, ...string[]]> = [
  ["workspace", "workspace.created"],
  ["goal", "goal.chosen"],
  ["reality", "reality.observed"],
  ["problem", "problem.recognized"],
  ["diagnosis", "diagnosis.accepted", "diagnosis.revised"],
  ["design", "design.accepted", "design.revised"],
  ["do", "action.completed"],
  ["outcome", "outcome.recorded"],
  ["reflection", "reflection.completed"],
  ["principle", "principle.accepted", "principle.revised"],
];

function ratio(numerator: number, denominator: number): number | null {
  return denominator > 0 ? Number((numerator / denominator).toFixed(4)) : null;
}

function median(values: readonly number[]): number | null {
  if (values.length === 0) {
    return null;
  }
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  if (sorted.length % 2 === 1) {
    return sorted[middle] ?? null;
  }
  return ((sorted[middle - 1] ?? 0) + (sorted[middle] ?? 0)) / 2;
}

function firstTime(
  events: readonly ProductEvent[],
  eventTypes: readonly string[],
  notBefore: number | null = Number.NEGATIVE_INFINITY,
): number | null {
  if (notBefore === null) return null;
  const wanted = new Set(eventTypes);
  for (const event of events) {
    if (wanted.has(event.eventType)) {
      const time = new Date(event.happenedAt).getTime();
      if (time >= notBefore) return time;
    }
  }
  return null;
}

export function summarizeProductEvents(
  inputEvents: readonly ProductEvent[],
  period: { from: string; to: string },
): ProductInsights {
  const byWorkspace = new Map<string, ProductEvent[]>();
  for (const event of inputEvents) {
    const events = byWorkspace.get(event.workspaceId) ?? [];
    events.push(event);
    byWorkspace.set(event.workspaceId, events);
  }
  for (const events of byWorkspace.values()) {
    events.sort(
      (a, b) =>
        new Date(a.happenedAt).getTime() - new Date(b.happenedAt).getTime(),
    );
  }

  const stageReach: Record<string, number> = {};
  for (const [stage, ...eventTypes] of STAGES) {
    const wanted = new Set(eventTypes);
    stageReach[stage] = [...byWorkspace.values()].filter((events) =>
      events.some((event) => wanted.has(event.eventType)),
    ).length;
  }

  let activatedWorkspaces = 0;
  let fullLearningLoops = 0;
  let repeatReflectionWorkspaces = 0;
  let workspacesWithOutcomeReview = 0;
  let workspacesWithReflection = 0;
  const timeToFirstProblemSeconds: number[] = [];

  for (const events of byWorkspace.values()) {
    const created = firstTime(events, ["workspace.created"]);
    const goal = firstTime(events, ["goal.chosen"], created);
    const reality = firstTime(events, ["reality.observed"], goal);
    const activationProblem = firstTime(events, ["problem.recognized"], reality);
    const firstProblem = firstTime(events, ["problem.recognized"], created);
    const outcomeReview = firstTime(events, ["outcome.reviewed"]);

    if (activationProblem !== null) {
      activatedWorkspaces += 1;
    }
    if (created !== null && firstProblem !== null) {
      timeToFirstProblemSeconds.push((firstProblem - created) / 1000);
    }
    if (outcomeReview !== null) {
      workspacesWithOutcomeReview += 1;
      if (events.some((event) =>
        (event.eventType === "principle.accepted" || event.eventType === "principle.revised") &&
        new Date(event.happenedAt).getTime() > outcomeReview
      )) {
        fullLearningLoops += 1;
      }
    }

    const reflectionDays = new Set(
      events
        .filter((event) => event.eventType === "reflection.completed")
        .map((event) => new Date(event.happenedAt).toISOString().slice(0, 10)),
    );
    if (reflectionDays.size > 0) {
      workspacesWithReflection += 1;
    }
    if (reflectionDays.size >= 2) {
      repeatReflectionWorkspaces += 1;
    }
  }

  const newWorkspaces = stageReach.workspace ?? 0;
  return {
    activationRate: ratio(activatedWorkspaces, newWorkspaces),
    activatedWorkspaces,
    fullLearningLoops,
    learningLoopRate: ratio(fullLearningLoops, workspacesWithOutcomeReview),
    medianSecondsToFirstProblem: median(timeToFirstProblemSeconds),
    newWorkspaces,
    period,
    reflectionReturnRate: ratio(
      repeatReflectionWorkspaces,
      workspacesWithReflection,
    ),
    repeatReflectionWorkspaces,
    stageReach,
    workspacesObserved: byWorkspace.size,
    workspacesWithOutcomeReview,
    workspacesWithReflection,
  };
}

export async function loadProductInsights(
  input: { days?: number; now?: Date } = {},
): Promise<ProductInsights> {
  const days = Math.min(Math.max(Math.trunc(input.days ?? 30), 1), 365);
  const to = input.now ?? new Date();
  const from = new Date(to.getTime() - days * 24 * 60 * 60 * 1000);
  const rows = await db()`
    SELECT workspace_id, event_type, happened_at
    FROM activity_events
    WHERE happened_at >= ${from} AND happened_at <= ${to}
    ORDER BY workspace_id, happened_at ASC
  `;
  const events: ProductEvent[] = rows.map((row) => ({
    eventType: String(row.event_type),
    happenedAt: new Date(String(row.happened_at)).toISOString(),
    workspaceId: String(row.workspace_id),
  }));
  return summarizeProductEvents(events, {
    from: from.toISOString(),
    to: to.toISOString(),
  });
}
