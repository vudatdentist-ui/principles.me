# Project harness — Principles.me

Harness v1 | Baseline inspected 2026-12-07 | Default branch main
Baseline commit: `68d734f973a4cbf12f82d70beea52556b55c98b4` (2026-12-01, ground practice suggestions in stated facts). Source observation, not a live deployment attestation.

## Goal and expected outcome
Help people and organizations evolve through observed Reality, meaningful Problems, Diagnosis, Design, Do, Outcome, Reflection and revisable Principles. Provide cited Shared Library evidence, private Reflection and Practice without treating AI suggestions as facts or silently writing durable state. Success is improved learning and decisions evidenced by users, with privacy and authorization intact.

## Authoritative sources
- Current product and architecture: [PROJECT_CONTEXT](../../PROJECT_CONTEXT.md), [Phase 6 architecture](../product/PHASE_6_ARCHITECTURE.md).
- Milestones and closeout: [ROADMAP](../../ROADMAP.md); current source/context and live evidence supersede historical descriptions. Do not invent Phase 7.
- UI, interaction and learning: [UI principles](../product/UI_PRINCIPLES.md), [interaction design](../product/INTERACTION_DESIGN.md), [product measurement](../product/PRODUCT_MEASUREMENT.md).
- Evidence and security: [review protocol](../engineering/REVIEW_PROTOCOL.md), [threat model](../security/THREAT_MODEL.md), [data retention](../security/DATA_RETENTION.md), [AGENTS](../../AGENTS.md).
- Shared Library ingestion is owned by PrinciplesRAG; this app only reads and queries it.

## Current progress and plan
| Work | Recorded state | Expected result |
| --- | --- | --- |
| Phases 0–5 | Complete per ROADMAP | Preserve durable evolution kernel and historical invariants. |
| Phase 6 | In progress / production per context | Coherent experience, privacy-safe product learning, quality/security, observability and data lifecycle closeout. |
| Current Library/Reflection/Principles/Practice | Described in current product context; main includes later changes | Verify actual routes, source grounding, private context boundaries and relevant regression evidence. |
| Next major phase | Not defined | Requires explicit product decision; prefer simplification, reliability and learning within phase 6. |

ROADMAP and older phase descriptions may predate the current entry/navigation surfaces. Resolve using current product context and code, and update canonical docs only with evidence/accepted intent. No new product scope is approved here.

## Current handoff
- Active task: `PRI-H03`. The UI audit reproduced a Library 503 when the primary model put a citation ID in prose and the fallback provider was unavailable. The retry now preserves the structured-output failure in this case. The real-PostgreSQL regression explicitly exercises both providers. [Failing baseline](https://github.com/vudatdentist-ui/principles.me/actions/runs/47798279064/job/146557462391).
- Release baseline: the public readiness endpoint returned `68d734f973a4cbf12f82d70beea52556b55c98b4` on 2026-12-07, matching upstream `main`. Database, schema and Library configuration reported ready. [Baseline release](https://github.com/vudatdentist-ui/principles.me/actions/runs/46707011064).
- Review scope: medium risk, AI provider failure handling. The original citation validator and abort behavior still apply, and the private Practice access checks run against PostgreSQL. Verify UI audit, Playwright, Foundation and Security at the new PR head before merge, then verify the new merged SHA in production.
- Remaining Phase 6 evidence: reconcile the current navigation and workbench with the published acceptance contract, verify product-learning results and recovery readiness, and record the crypto inventory.
- Validation: follow AGENTS and review protocol (quality, secrets, typecheck, unit, real PostgreSQL integration, restore, build, lint and Playwright as applicable). Verify authorization/privacy negative paths and browser behavior. Never send private text to public search or analytics.
- Main is production release source. Do not merge or dispatch merely to validate harness documentation without existing gates and authorization.

## Maintain this handoff
Update PROJECT_CONTEXT and ROADMAP for accepted product/phase changes; use linked current evidence rather than duplicating history. Record task ID/goal, scope, status, acceptance, exact command/result/SHA/evidence, blockers and one next action. Keep production and merge state separate.

## Executable harness v2–v5

Read [OPERATING.md](OPERATING.md), [project configuration](../../.harness/project.json) and [current machine-readable state](../../.harness/state.json). Run `python .harness/harness.py plan` and `validate` at the start of work. Keep state and canonical evidence current. Passing harness CI is not production authorization.
