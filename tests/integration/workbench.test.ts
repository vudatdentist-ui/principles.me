import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { test } from "node:test";
import { createAccount } from "../../features/auth/repository";
import { closeDatabaseForTests, db } from "../../lib/db/client";
import { journalEntries, principlesWorkbench, writeWorkbench } from "../../features/workbench/repository";

test("private notes, decisions and revisions follow the workspace and preserve the original decision", async () => {
  process.env.AUTH_SIGNUP_MODE = "open";
  const owner = await createAccount({ email: `owner-${randomUUID()}@example.test`, passwordHash: "fixture" });
  const other = await createAccount({ email: `other-${randomUUID()}@example.test`, passwordHash: "fixture" });
  try {
    const write = (action: Parameters<typeof writeWorkbench>[0]) => writeWorkbench(action, owner.workspaceId, owner.userId);
    const entry = await write({ action: "journal-create", kind: "error", body: "Predicted too soon", lesson: "Write the downside" });
    assert.ok(entry);
    assert.deepEqual(await journalEntries(other.workspaceId, entry), []);
    assert.equal(await writeWorkbench({ action: "principle-create", origin: entry, trigger: "X", rule: "Y", rationale: "" }, other.workspaceId, other.userId), null);
    const principle = await write({ action: "principle-create", origin: entry, trigger: "Before committing", rule: "Write the downside", rationale: "" });
    assert.ok(principle);
    const decision = await write({ action: "decision-create", principleId: principle, situation: "Set a deadline", expected: "Spot hidden dependencies" });
    assert.ok(decision);
    assert.equal(await writeWorkbench({ action: "decision-review", id: decision, outcome: "Private", adherence: "followed" }, other.workspaceId, other.userId), null);
    assert.equal(await write({ action: "decision-review", id: decision, outcome: "A supplier might miss the deadline", adherence: "followed" }), decision);
    assert.equal(await write({ action: "decision-review", id: decision, outcome: "Rewrite", adherence: "partly" }), null);
    const before = await principlesWorkbench(owner.workspaceId);
    const change = { action: "principle-revise", id: principle, version: before.principles[0].version,
      trigger: "Before committing", rule: "Ask about dependencies", rationale: "", state: "trusted", reason: "The review found a dependency" } as const;
    assert.equal(await write(change), principle);
    assert.equal(await write(change), null);
    const after = await principlesWorkbench(owner.workspaceId);
    assert.equal(after.decisions[0].rule, "Write the downside");
    assert.equal(after.principles[0].rule, "Ask about dependencies");
    assert.equal(after.versions[0].previousRule, "Write the downside");
    assert.equal(after.versions[0].revisedRule, "Ask about dependencies");
    const [note] = await journalEntries(owner.workspaceId, entry);
    assert.equal(await write({ action: "journal-delete", id: entry, version: note.version }), entry);
    assert.equal((await principlesWorkbench(owner.workspaceId)).principles[0].origin, null);
  } finally {
    await db()`DELETE FROM workspaces WHERE id IN (${owner.workspaceId}, ${other.workspaceId})`;
    await db()`DELETE FROM users WHERE id IN (${owner.userId}, ${other.userId})`;
    await closeDatabaseForTests();
  }
});
