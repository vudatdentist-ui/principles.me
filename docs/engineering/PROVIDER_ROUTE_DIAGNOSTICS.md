# Diagnosing the primary model route

Observed on 2026-12-07 with production release `b32c4d4d2cf4356d92415a8cda1faa3c55f32bd7`.

| Check | Observation |
| --- | --- |
| Library from the dedicated smoke identity | Three books-only questions succeeded with book citations. An external comparison in 6.88 seconds found both web and research sources and cited research abstracts. |
| Structured service logs from the same observation window | The general LiteLLM primary path reported ten provider failures and used DeepSeek fallback ten times. DeepSeek reported eight successful generations and two rejected outputs. A green application readiness response coexisted with primary-provider failure. |
| Configured production LiteLLM URL from the app container | Both model list and response endpoint returned HTTP 530. The public address returned Cloudflare error 1033, which denotes a tunnel without a healthy connector. |
| Existing private gateway from the same app container | Liveliness succeeded. The general app credential returned `no_db_connection` on the model list. The owner-specific gateway configuration could list its intended model and complete a minimal synthetic response. |

The provider path and app credential must both be verified. The configured public route currently adds a tunnel dependency for a service that already shares a private network with the app. Prefer the private route for traffic between those containers once it has a properly scoped general-use credential and approved model mapping. Treat external clients of the public gateway as a separate service surface. Preserve the owner entitlement boundary, per-user isolation and existing fallback behavior.

On release `2cda26d2b556f034ad6a20fbe77a9fddcd530c23`, the exact-SHA monitor and canonical route checks passed. A books-only smoke on that release returned eight citations. Its stage timings were 704 ms planning, 288 ms book retrieval and 3,523 ms synthesis. The external stage returned immediately because the request disabled comparison. This sample prioritizes model/provider reliability for that workload. [Production deployment](https://github.com/vudatdentist-ui/principles.me/actions/runs/47815416958)

## Verify a recovery without exposing prompts or credentials

From the deployment host run `docker exec principles-web node scripts/probe-primary-model.mjs`. It uses the service's configured general-use route. It sends one synthetic structured request, uses no fallback, and returns a nonzero exit code on failure. It logs only status, HTTP status and elapsed time. Keep it separate from readiness and deploy canaries so an outage of one provider does not block releases while the approved fallback works.

1. Confirm the exact deployed SHA. From the app container, record only the HTTP status and normalized error category for the configured model list and a minimal synthetic response. Check the expected model is listed and the response contains output.
2. Check private gateway liveliness separately from authenticated inference. If the general app credential depends on gateway storage, verify that storage and role mapping before switching URLs. Keep the owner-only credential scoped to the owner workflow.
3. Exercise an ordinary signed-in account and the owner account separately. Verify which provider actually answered and confirm the configured fallback with a fixture that simulates primary failure. Keep credentials and raw provider responses out of logs, handoffs and tickets.
4. Use the approved release or infrastructure path for any routing or credential change. Verify the same canary, exact public SHA and fallback counters after promotion.

[Cloudflare tunnel error 1033](https://developers.cloudflare.com/support/troubleshooting/http-status-codes/cloudflare-1xxx-errors/error-1033/)

## Agent release authority

The 2026-12-07 GitHub read showed no effective rules for `main` and no protection rules on the production environment. The existing workflows provide useful independent checks, but the repository has no platform enforcement evidence yet. Before granting automated agents release privileges, verify owner-controlled required checks and protected workflow approvals using a disposable branch. Keep the identity that changes these policies separate from the identity that implements application changes.
