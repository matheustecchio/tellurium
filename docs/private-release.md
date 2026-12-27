# Private release rehearsal

The Tellurium maintainer owns release decisions and incident response. The
backend owner handles database or account incidents, the ingestion owner handles
worker and source incidents, and the maintainer coordinates both when a source
or provider must be suspended. For the fixture rehearsal, the maintainer can
exercise all three roles.

The current release decision is to keep Tellurium available as a local MVP.
Rehearsal results are evidence for a future decision. A wider trial requires a
maintainer to review the open risks, approve the proposed audience and record
that decision on [the roadmap](https://github.com/matheustecchio/tellurium/issues/10).

## Trust boundary

The published fixture build uses a loopback web listener. The rehearsal runs the
same images under a fresh Compose project name. It publishes only
`127.0.0.1:4443` on the test host, using HTTPS for `tellurium.invalid` with a
one-day certificate. Bind the browser to the test host and trust only the
certificate generated for that run. Never install that certificate system-wide.

The API, worker and PostgreSQL have no host port mapping. They share an internal
Docker network with the proxy. The proxy also has an ingress bridge for its
host port. A Docker administrator can still access these resources and must be
trusted. Only the proxy listens for reader traffic. The operator status listener
binds to loopback inside the API container and is queried with `docker compose
exec`. PostgreSQL and operator access require private administrative access.

The proxy terminates TLS 1.2 or newer and accepts the synthetic host. It
reconstructs the forwarded scheme and peer address instead of trusting their
client-supplied values. Axum owns session cookies and private API cache headers.
The proxy caps request bodies at 16 KiB, reserves three seconds for upstream
connection and 30 seconds between upstream reads, and disables response
caching for API traffic. Asset caching and the PWA shell contain public assets
only. Rehearsal cookies are Secure, HttpOnly and SameSite=Lax.

Runtime API, worker and database containers have no permitted external
destinations. Builds may use the pinned image registries and dependency
registries. The provider fault uses an invented destination in an isolated
network. Live sources stay disabled. A future host needs a reviewed egress
allowlist for permitted official sources and separately approved providers.

| Classification | Examples | Handling |
| --- | --- | --- |
| Public editorial | Published permitted facts, citations, shell assets | May be displayed under source policy. Preserve attribution. |
| Private reader data | Account, reading state, follows, preferences | Restrict access to the reader and authorized recovery operators. |
| Secrets and sensitive content | Passwords, session tokens, provider keys, context, backup keys | Keep values out of logs and issue reports. Store backup keys separately. |
| Restricted operations | Aggregate status and service lifecycle | Keep on the administrative interface. Share redacted summaries. |

Use synthetic accounts and facts for rehearsal. The provisional capacity
assumption is a private trial of up to 25 concurrent readers with a 10 request
per second average. The test replays 24 reads at concurrency six. It verifies
the signal path and persistence under bounded traffic. A capacity review remains
required before admitting real traffic. Before a private trial, provision room
for one encrypted daily backup and a separate verified restore, aim for a
24-hour recovery point and a two-hour recovery time, and time the restore.

## Signals and incident response

Set `OPS_BIND_ADDR=127.0.0.1:8081` on the API container to enable
`curl -fsS http://127.0.0.1:8081/status` inside that container. Outside Compose,
bind an unused local port on a trusted host. The public API never mounts this
route. The response is private and no-store.

The counters use fixed aggregate fields without routes, request identifiers,
reader identifiers or payloads. Counters reset on API restart. Take differences
between successive samples. Use elapsed milliseconds divided by requests for
mean latency and the one-second count for the slow request rate. Check worker
container health and compare time since the last successful run with time since
the last run that added evidence. Quiet sources can complete successful runs
without producing new evidence. Source registry timestamps identify the stale
source for an authorized operator.

| Observe | Act |
| --- | --- |
| PostgreSQL probe fails or the pool has zero idle connections and is at capacity for three consecutive 30-second samples | Pause additional traffic, confirm database access and disk use, verify API recovery after the database returns. |
| At least 20 requests and over 5% 5xx or over 10% taking at least a second within five minutes | Pause traffic increases and check pool, worker and provider status. |
| Worker exits, heartbeat is unhealthy, or a lease remains expired for two samples | Check the worker and confirm another scheduled attempt finishes after restart. |
| An approved enabled source has no success for an hour | Review its permission, retry state and upstream availability. Suspend that source if its rights or integrity are in doubt. |
| External provider failures rise while the database and editorial paths are healthy | Freeze external sends, offer deterministic analysis and review provider configuration. |

Keep proxy access logs off. Suppress request-bearing proxy error lines as well.
Use Docker lifecycle, health checks and the aggregate counters for triage.
Keep incident timestamps, release revision, aggregate counts and outcome.
Exclude request URLs and queries, account data, source bodies and raw provider
responses from reports.

1. Freeze provider sends with `ALLOW_EXTERNAL_AI=false`, recreate the API and
   verify external analysis is disabled. Credentials already sent upstream
   require provider-side revocation. Clear saved settings and follow the
   [key rotation procedure](../backend/PROVIDERS.md#key-rotation) for suspected key compromise.
2. Pause the independent worker if ingestion can compound the incident. Apply
   the [source decision and withdrawal procedure](sources.md) for a rights
   change. Check the citation, feed and AI paths before traffic returns.
3. Use the [account security procedures](account-security.md) to close
   registration and revoke affected sessions. For system-wide credential
   exposure, keep traffic paused and use a controlled restore with no sessions.
4. Take a verified backup before applying migrations. A previous binary is a
   candidate only after a private compatibility test against the migrated
   schema. Migrations move forward. If compatibility fails, keep traffic paused
   and restore into a separate quarantined target using [backup recovery](recovery.md).
5. Continue only when health is stable for five minutes, the worker can finish
   a cycle, authorization and rights checks pass, and restore validation
   confirms the reader cursor and citations. Revert to a verified compatible
   binary if the rollout alone caused the regression. Keep traffic paused if
   recovery or the rights review fails.

## Run and record

Use Linux Docker Engine, a current Compose plugin that supports `!override`,
OpenSSL and Node 24. Ensure the rehearsal port is free. The runner generates
throwaway configuration, builds the release services and checks that its
project's containers, volume and networks are gone after the test.

```sh
npm ci --prefix tests
(cd tests && npx playwright install --with-deps chromium)
npm run test:private --prefix tests
```

The HTTPS browser probe logs a fixed `pwa.*` stage on failure. Fixture
publication, the secure document, story rendering, worker registration,
activation, controller acquisition, cache isolation, offline navigation and
same-origin traffic have separate stages. The test waits for resolved
registration and activation predicates, then observes the controller on the
original document. The offline deep link must return a document from the
service worker and render the application’s offline state.

Run `node --test tests/private-pwa.test.mjs` for the loopback TLS regression with
Chromium and OpenSSL. Its synthetic faults verify that a missing precache asset
fails at activation and that a cached API response fails at cache isolation.
In **Verify local release**, the manual `repeat_private_pwa` input runs the
full rehearsal followed by four PWA-only rehearsals. Each run creates a fresh
Compose project and browser context and verifies teardown. The job records the
runner image and Playwright version.

The suite checks the certificate and wrong-host rejection, port inventory, PWA
cache isolation, Secure sessions, worker and source signals, provider failure,
database recovery, failure of a corrupted migration checksum, and a separate
quarantined restore. On Windows, `node tests/desktop-https.mjs` uses the native
transport with a separate loopback TLS fixture. Its test process trusts only
the fixture certificate in addition to the system store and checks rejected
redirects, incorrect names and untrusted certificates. Review
[the Windows reader check](../tests/README.md#windows-application) for the
separate packaged application journey.

For each release candidate, record its commit and image digests, lockfile and
dependency audit results, base image review, migration compatibility, backup
age, recovery duration and the test run. Keep open risks and owners visible.
Live source rights and outbound policy belong to the ingestion owner. Mail
delivery, real provider approval, capacity measurements and the hosting decision
belong to the maintainer. Real devices and distribution are tracked in #22 and
#23. This rehearsal provisions no public infrastructure or paid services.
