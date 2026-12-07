# Project harness — Principles.me

Harness v1 | Baseline inspected 2026-12-07 | Default branch main
Baseline commit: `68d734f973a4cbf12f82d70beea52556b55c98b4` (2026-12-01, ground practice suggestions in stated facts). Source observation, not a live deployment attestation.

## Goal and expected outcome
Help people and organizations evolve through observed Reality, meaningful Problems, Diagnosis, Design, Do, Outcome, Reflection and revisable Principles. Provide cited Shared Library evidence, private Reflection and Practice without treating AI suggestions as facts or silently writing durable state. Success is improved learning and decisions evidenced by users, with privacy and authorization intact.

## Authoritative sources

- [Current product](../../PROJECT_CONTEXT.md) and [authenticated navigation](../../features/shell/app-shell.tsx). The workbench opens at Library and exposes Journal, My principles and Practice. Earlier phase documents preserve historical decisions.
- [UI principles](../product/UI_PRINCIPLES.md), [interaction design](../product/INTERACTION_DESIGN.md) and [privacy-safe measurement](../product/PRODUCT_MEASUREMENT.md).
- [Release protocol](../engineering/REVIEW_PROTOCOL.md), [threat model](../security/THREAT_MODEL.md), [data retention](../security/DATA_RETENTION.md) and [crypto inventory](../security/CRYPTO_AGILITY.md).
- [PrinciplesRAG](https://github.com/vudatdentist-ui/PrinciplesRAG) owns offline preparation and import. This app reads its catalog and queries the shared index.

## Engineering priorities

| Decision | Evidence and acceptance |
| --- | --- |
| Keep the current Next.js/PostgreSQL workbench and deployment | The restored production SHA was `dede4e69ec64dc191966ec8fb898ebdced90c26c`. [Its release](https://github.com/vudatdentist-ui/principles.me/actions/runs/47860047537) exercises database restore, authenticated workbench routes and a cited answer. Preserve these contracts with every change. |
| Let agents develop through isolated branches and PRs | Require reproducible runbooks and evidence tied to tested SHAs. Keep release verification read-only. Production status publishing belongs only to the deploy job. Main and the production environment had no explicit protection on 2026-12-07. Before granting unattended writes, validate both an accepted reviewed merge and denied direct/tampered changes under independent ownership. |
| Keep TypeScript on request orchestration | The [Library answer path](../../features/evidence/library-answer.ts) waits on model planning, concurrent retrieval and model synthesis. Profile wall time and CPU separately with synthetic queries before proposing any runtime port. Offline [package preparation](https://github.com/vudatdentist-ui/PrinciplesRAG/blob/main/scripts/prepare-release.py) is a bounded Rust candidate only if input validation or hashing dominates measured runtime. Compare wall time, peak memory and malformed package behavior with identical fixtures. Preserve vector/doc compatibility and rollback. |
| Prepare protocol-by-protocol PQC migration | Record current negotiation, signing, provider, owners and rollback. Reproduce edge and direct-origin capability using the [TLS baseline](../security/CRYPTO_AGILITY.md). Check Cloudflare-to-origin behavior and encrypted off-host recovery before proposing a trust policy change. |

## Resume an approved change

Run `python .harness/harness.py validate` and `python .harness/harness.py plan`. Verify upstream Git, CI and the actual live SHA. Record a scoped task, authorization, exact test commands and acceptance evidence before material edits. During release, the existing protocol checks the merged SHA on production. Record new measurements separately from historical observations. The selected task is an execution record, and changes to product direction require an owner decision.

## Executable harness v2–v5

Read [OPERATING.md](OPERATING.md), [project configuration](../../.harness/project.json) and [current machine-readable state](../../.harness/state.json). Run `python .harness/harness.py plan` and `validate` at the start of work. Keep state and canonical evidence current. Passing harness CI is not production authorization.
