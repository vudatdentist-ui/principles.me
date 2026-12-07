# Cryptographic inventory and migration

Baseline observed 2026-12-07 against deployed commit `dede4e69ec64dc191966ec8fb898ebdced90c26c`. Record observations per connection and key purpose. A successful handshake on one leg gives no evidence about any other leg.

| Boundary | Evidence today | Next measurement |
| --- | --- | --- |
| Client to Cloudflare | Separate hostname-verified OpenSSL 3.5.5 TLS 1.3 handshakes to `principles.me:443` negotiated `X25519` and `X25519MLKEM768`. The peer used `ecdsa_secp256r1_sha256` for handshake authentication. | Test current mobile, desktop and automation clients before any compatibility policy change. Record group and signature separately. |
| Direct probe to the VPS origin | With production SNI, hostname and certificate verification, OpenSSL 3.5.5 negotiated both TLS 1.3 X25519 and X25519MLKEM768 in separate connections. The peer used rsa_pss_rsae_sha256. | Repeat after changing the origin certificate or proxy and test classical compatibility. |
| Cloudflare to VPS origin | The deployment declares an HTTPS Traefik router with a Let's Encrypt certificate resolver. Active Cloudflare origin mode, negotiated group and certificate lifecycle need verification. | Read the authoritative origin configuration and observe negotiated groups on a staging route. Exercise fallback, certificate rotation and exact-SHA canary before proposing production enforcement. |
| Identity and sessions | [Password hashes](../../features/auth/password.ts) carry an algorithm marker and scrypt parameters. [Session and token storage](../../features/auth/repository.ts) uses random opaque tokens and SHA-256 digests. [Pmail authorization](../../features/auth/pmail.ts) uses a SHA-256 PKCE challenge. | Inventory the Pmail server transport and any signing or exchange keys. Keep password hashing and opaque-token lifecycle independent of the public-key migration. Validate dual-read compatibility before an encoding change. |
| PostgreSQL and backups | [Deploy](../../scripts/deploy-production.sh) writes custom-format dumps to a Docker volume and restores a pre-migration dump before deploying. Volume encryption, off-host copies and independent key recovery require separate operational evidence. | Inventory retention, storage encryption and transport for every copy. Exercise recovery from an independently stored encrypted dump in isolation. Measure RPO and RTO before claiming disaster recovery. |
| AI/RAG, public search and release transport | The app has separate provider transports. GitHub deploy uses SSH with a pinned known-host trust configuration and verifies the released SHA. A commit or build SHA identifies the release. | Inventory protocol versions, trust anchors and any signing or key-exchange algorithms at each connection. Record rotation owners for managed and external services. |

## Migration order

1. Prioritize long-lived private journal and organization data, backup copies and credentials on transport paths. Record algorithm, purpose, provider/version, trust anchor, rotation procedure, retention and evidence date. Store metadata without key values, tokens or private content.
2. Exercise hybrid TLS on staging using established implementations. Compare successful handshakes, error rates and latency with the current profile. Include TLS mismatch, legacy client and certificate rotation cases. Keep the origin policy reversible and use health and authenticated canaries as rollout gates.
3. Evaluate signature compatibility separately for origin authentication, SSH and release provenance. Test rotation with old and new credentials, then test retirement and recovery. Require an independent reviewer and operator approval for production trust-root or credential changes.
4. Treat backup crypto changes as a migration. Keep existing backups recoverable for their retention window and prove a clean restore from each supported format. Record the result and recovery time in the Harness without storing secrets or restored data.

## Reproduce the TLS baseline

Run `python .harness/tls_baseline.py` with OpenSSL 3.5 or newer on PATH. If needed, pass `--openssl <path-to-openssl>`. A trusted operator may pass `--origin <public-origin-ip>` from deployment inventory to test the VPS directly. The probe verifies the production hostname and chain in each connection, offers one group per handshake and records only the protocol, negotiated group and peer signature. An unsupported client, failed handshake or incomplete result produces a nonzero exit.

The direct test measures capability using the operator's TLS client. Observe real Cloudflare-to-origin connections independently before changing policy. Update the Harness inventory as the remaining boundaries are verified.

References: [NIST IR 8547 transition guidance](https://nvlpubs.nist.gov/nistpubs/ir/2026/NIST.IR.8547.pdf), [NIST NCCoE migration project](https://pages.nist.gov/nccoe-migration-post-quantum-cryptography/), [Cloudflare origin key agreement and signatures](https://developers.cloudflare.com/ssl/post-quantum-cryptography/pqc-to-origin/).
