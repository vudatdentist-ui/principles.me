# Principles.me production recovery

For the current VPS application and PostgreSQL instance. Begin with read-only observations. Record the observed time, exact release SHA, failed check and link to the evidence. Do not copy user records or credentials into incident notes.

## Identify the failure

1. Compare `git rev-parse origin/main` after fetching with `https://principles.me/api/health`. Record its HTTP code and `version`. A healthy older SHA is a release delay or failure, so inspect the exact workflow run before retrying.
2. Inspect the Deploy production job for that SHA. Identify whether build, pre-migration restore, migration, authenticated canary, promotion or public verification failed. Use `node scripts/verify-canonical-routing.mjs` to verify public routing separately.
3. If public readiness passes, inspect the actual user path. Use the dedicated smoke identity for `scripts/smoke-production.mjs`. It checks Pmail authorization, authenticated Library retrieval and the workbench pages with synthetic data.
4. If a request fails, inspect the specific service and bounded time window. Keep PostgreSQL readiness, provider configuration and successful retrieval as distinct observations. Escalate shared VPS incidents to the operator instead of restarting multiple projects.

## Recover the application release

Use the release workflow's exact-SHA evidence. A failure before promotion should leave the active release available. After promotion, prefer a reviewed revert merged to `main`, using the normal CI and deploy gates. Inspect migration compatibility first. The release workflow does not reverse a database migration.

Completion evidence is the exact recovered SHA from public readiness, canonical redirects, the authenticated canary, and the originally failing user flow.

## Recover the database

The available deploy snapshots are PostgreSQL custom-format dumps on the VPS backup volume. CI restores into a fresh database and the release deploy verifies a pre-migration dump. This proves those restore paths. Loss of the VPS requires an independent recovery copy.

For a recovery rehearsal, use an isolated PostgreSQL instance with no production application writers, the matching PostgreSQL major version, and a fresh database. Verify the selected backup's recorded checksum, restore with `pg_restore --exit-on-error`, verify the expected migration IDs and checksums, and test representative read and write flows with the corresponding app version. Keep access to restored production data restricted. Record the backup timestamp, completed recovery time and the recovery-point gap. Obtain explicit operator approval before any production cutover or irreversible action.

Before enabling scheduled off-host recovery, identify the approved storage owner and destination, encryption and key recovery procedure, retention, alert recipient, and recovery targets. Validate an encrypted copy and its decryption in the isolated rehearsal before scheduling. Keep the recovery copy outside the VPS failure domain.

On 2026-12-07, an isolated PostgreSQL 17 fixture passed `pg_dump` → Restic 0.20.0 encrypted repository → `restic check --read-data` → restore into a fresh database. The rehearsal verified the restored row and took 5.8 seconds on a synthetic fixture. Production RPO, RTO, backup destination and key recovery still require an off-host rehearsal. [Restic backup and failure behavior](https://restic.readthedocs.io/en/stable/040_backup.html#reading-data-from-a-command).
