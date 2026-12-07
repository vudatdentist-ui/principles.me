# Long-term architecture decisions

Baseline reviewed 2026-12-07 on production commit `b32c4d4d2cf4356d92415a8cda1faa3c55f32bd7`. GitHub release and public health agreed on this commit.

## Product and runtime boundaries

Keep the signed-in Shared Library, Journal, My principles and Practice workbench and its Workspace records. Next.js owns UI and server orchestration. PostgreSQL owns durable state and transactional boundaries. PrinciplesRAG owns offline processing and AnythingLLM/LanceDB owns shared retrieval. Keep differences between shared evidence and private records observable and tested. Earlier phase documents describe how records evolved.

## Runtime and Rust

Three sequential books-only production smoke questions returned cited answers in 5.05, 8.09 and 7.73 seconds. The catalog returned seven titles in 149 ms. The matching window showed six successful DeepSeek model calls with a median of 1.30 seconds and a maximum of 3.46 seconds. This is a small synthetic sample, with no concurrency or CPU profile. Library orchestration already uses asynchronous provider calls and bounded results.

Keep the application in TypeScript. Measure Library planning, book retrieval, external retrieval and synthesis independently, and correlate the distributions with fallback events and a CPU profile before changing runtime. Changing the language of orchestration cannot reduce upstream inference time. A pure local transform can first be simplified or isolated in a Node worker. Consider a Rust CLI or worker for a demonstrated CPU-heavy or untrusted batch workload, such as offline index/package validation in PrinciplesRAG, if profiling in that repository supports it. Compare the existing implementation and Rust against the same anonymized input corpus, output invariants, p95, peak RSS, crash containment, integration cost and rollback. Prefer an existing maintained implementation when it meets the same requirements. A benchmark of a standalone parser alone cannot justify splitting a live service. [Node.js worker guidance](https://nodejs.org/api/worker_threads.html).

## Agent operations

Agents should resume from exact repository and public release evidence. After release run `python .harness/harness.py monitor --probe --expected-sha <full-sha>`. Use the provenance of CI and release logs when marking work verified. Monitor readiness on a schedule and diagnose failures using bounded, metadata-only evidence. Repository-controlled state indexes decisions and evidence. Give unattended production writes a separately governed trust boundary before enabling them.

## Crypto agility

For current observations see the [crypto inventory](../security/CRYPTO_AGILITY.md). Prioritize confidentiality of long-lived private records and backups. Track each transport separately, including the GitHub-to-VPS SSH handshake, Cloudflare-to-origin negotiation, Pmail and provider hops. Observe the active group and signature separately. Verify old and new clients and restore paths before putting a new algorithm on a required path. Use maintained TLS, SSH and backup implementations with compatible fallback and tested rollback.

## Next evidence

1. Observe live Library stage timings and fallback counts for representative books-only and comparison requests. Profile local CPU if the remaining time can justify a component change.
2. Exercise a release handoff from another checkout and confirm exact-head CI and deploy evidence can be recovered without chat history.
3. Measure actual Cloudflare-to-origin and release transport negotiation. Confirm an approved off-host encrypted backup destination and independent key recovery before moving production records.
