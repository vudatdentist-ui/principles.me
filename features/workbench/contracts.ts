import { z } from "zod";

const text = (max: number) => z.string().trim().min(1).max(max);
const optionalText = (max: number) => z.string().trim().max(max);
const id = z.uuid();
const version = z.string().regex(/^\d{1,10}$/);
export const JOURNAL_BODY_LIMIT = 32_000;
const journal = {
  kind: z.enum(["note", "error"]),
  body: text(JOURNAL_BODY_LIMIT),
  lesson: optionalText(3000),
};
const principle = { trigger: text(500), rule: text(1500), rationale: optionalText(3000) };
const simplePrinciple = { title: text(1500), description: optionalText(3000).default("") };
export const workbenchAction = z.discriminatedUnion("action", [
  z.strictObject({ action: z.literal("journal-create"), ...journal }),
  z.strictObject({ action: z.literal("journal-update"), id, version, ...journal }),
  z.strictObject({ action: z.literal("journal-delete"), id, version }),
  z.strictObject({ action: z.literal("principle-create"), ...principle, origin: id.optional() }),
  z.strictObject({ action: z.literal("principle-add"), ...simplePrinciple, origin: id.optional() }),
  z.strictObject({ action: z.literal("principle-edit"), id, version, ...simplePrinciple }),
  z.strictObject({
    action: z.literal("principle-revise"), id, version, ...principle, reason: text(2000),
    state: z.enum(["testing", "trusted", "challenged", "retired"]),
  }),
  z.strictObject({ action: z.literal("decision-create"), principleId: id, situation: text(3000), expected: text(3000) }),
  z.strictObject({
    action: z.literal("decision-review"), id, outcome: text(3000),
    adherence: z.enum(["followed", "partly", "departed"]),
  }),
]);

export type WorkbenchAction = z.infer<typeof workbenchAction>;
export type Entry = {
  id: string; version: string; kind: "note" | "error"; body: string; lesson: string | null; createdAt: Date;
};
export type Principle = {
  id: string; version: string; trigger: string; rule: string; rationale: string | null;
  lifecycleState: string; origin: string | null;
};
export type PrincipleVersion = {
  id: string; principleId: string; previousTrigger: string; previousRule: string; previousRationale: string | null;
  revisedTrigger: string; revisedRule: string; revisedRationale: string | null; previousState: string;
  revisedState: string; reason: string; createdAt: Date;
};
export type Decision = {
  id: string; principleId: string; trigger: string; rule: string; situation: string; expected: string;
  outcome: string | null; adherence: "followed" | "partly" | "departed" | null; createdAt: Date; reviewedAt: Date | null;
};
