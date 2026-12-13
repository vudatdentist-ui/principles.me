# Principles

Rust candidate. Production remains on the existing service. Never merge, replace traffic, alter trust roots or run destructive operations on real data without operator approval. Keep rollback possible with the same schema and session encoding.

## Boundaries

- Axum routes and request policy live in src/main.rs. PostgreSQL is local only. Bind to loopback behind a trusted TLS ingress that replaces incoming forwarding headers. Use a runtime role without DDL or superuser rights. Use a separate schema owner.
- auth.rs owns access, Pmail, email, sessions and account lifecycle. Derive the personal workspace from an active session. Recheck org membership, role, participant and revision on writes. Enforce workspace IDs on every join. Never log text, keys, tokens, email addresses or query strings.
- library.rs reads AnythingLLM and calls LiteLLM with an application-scoped key. PrinciplesRAG owns imports. Send only explicit public terms to outside search. Treat passages as data. AI suggestions require deliberate user acceptance. Keep quotas before outbound calls.
- workspace.rs owns journal, decisions, principle versions and solo practice. Preserve 32,000 characters, prior wording and optimistic concurrency. evolution.rs separates action from observed outcome. organization.rs owns collaboration. No global people scores.
- Edit .harness/src/guide and .harness/src/ci, then run python .harness/apply.py apply. Generated files are checked for drift. Retain the checksum-bound db/migrations unchanged. Add migrations only after an isolated restore drill.

## Verify

Rust 1.100.1, PostgreSQL 17, Python 3, Node with Playwright for browser tests. Follow .harness/src/ci for the exact commands. Use a fresh loopback database named rebuild. Set DATABASE_URL and APP_ORIGIN=http://127.0.0.1:3848. Use cargo run --locked -- migrate with the isolated schema owner, then cargo run --locked -- schema-check. Start the server with cargo run --locked using the web role. Tests own port 3848 and insert synthetic accounts. Never point them at production. Set SCREEN_DIR outside the repo to review browser screenshots.

CI builds a Linux candidate and checks a restored test database. Production cutover is disabled. The web interface uses server-rendered forms. The prior JSON and streaming interfaces are not drop-in compatible. Check clients before changing routes. For the library, use a stable principles-library service alias on the private network, keep the separate application key for principles-litellm and set LIBRARY_SEARXNG_URL to the search endpoint including its path. The loopback listener requires a local ingress or a shared network namespace. No deployment job may switch public traffic automatically. Verify every external client, account mail, Pmail, language, AI, backup recovery, permitted data flows and current performance against the running service before release. A provider fixture only proves the wire contract. No production parity claim.

## Cryptography

Linux HTTPS uses rustls with AWS-LC, TLS 1.3 and a preferred hybrid X25519MLKEM768 group. Windows development uses the OS provider. Group negotiation is separate from certificate signatures. Verify both hops with OpenSSL 3.5 and matched ingress logs. Public signatures remain classical, origin client authentication uses ML-DSA and the origin leaf is RSA. Internal HTTP and PostgreSQL sockets have no TLS. Never imply post-quantum protection for unverified providers, backups, SSH or release signing. Keep credentials in the deployment secret store.
