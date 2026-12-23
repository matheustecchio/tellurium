# Integration boundaries for 0.1.0

The contract is [OpenAPI](../contracts/openapi.yaml), generated in frontend/src/api-schema.d.ts. Apply [numbered SQL migrations](../backend/migrations) with SQLx on both process startups. Do not edit an applied migration. All processes use DATABASE_URL. This is a local release with no public deployment.

## Core

Own backend/src/api.rs, api/, db.rs, db/, bin/api.rs, bin/admin.rs, tests/timetable.rs, tests/accounts.rs and backend/README.md. Keep the public router(pool) signature for tests. Use submodules declared inside api.rs or db.rs. No manifest, DTO, lib.rs or schema edits. Use parameter binding and concrete typed results.

Guests see public reporting without anyone else's read or bookmark state. Optional guest analysis uses the deterministic provider. Require sessions for personal writes, saved views and provider settings. Never expose the CLI-only demo cursor. Reject invalid payloads using sanitized Problem JSON. All writes including auth need X-Tellurium-Client set to 1. No permissive CORS. Set Cache-Control no-store. Use HttpOnly SameSite=Lax session cookies with path /, SESSION_SECURE=true for HTTPS, local HTTP default false. BIND_ADDR defaults to 127.0.0.1:8080. Source enablement requires an authenticated admin, approved policy and ALLOW_LIVE_SOURCES=true for official sources. A local `admin <email>` binary promotes an existing reader. No implicit first-user administrators.

Use visible_stories for all user-facing reporting including standalone evidence. Resolve lang=pt-BR with per-field English fallback, including timeline text. Return list objects exactly as specified. Sort history by last read, bookmarks by saved time, home by follows then change recency. A repeat read of the same version refreshes history. A stale acknowledgement never regresses a cursor. Filter with q, topic, view, limit and offset. Keep the evidence id stable.

The lead wires provider routes after integration. Keep the initial analyze function callable in the core branch. Expose from api.rs the pool + HeaderMap session lookup, failure type, JSON extraction and language-aware story lookup for the lead. Document signatures. Preserve db::connect and the existing demo db::read wrapper for the CLI. Add db::read_for(pool, reader_id, id, revision, at) for application accounts. Keep DTOs in independent modules for new routes.

## Ingestion

Own backend/src/ingestion.rs, ingestion/, seed.rs, bin/worker.rs, bin/fixture.rs, tests/ingestion.rs, fixtures/ and backend/INGESTION.md. No other modules. Keep the previously public seed::bulletin and ingestion::ingest compatible. The lead connects the optional FIXTURE_READER_ID CLI switch to read_for during integration.

Use a 900 second default WORKER_INTERVAL_SECONDS. The `worker` binary runs independently. `worker --once` processes the same sources exactly once. INGESTION_MODE=fixtures by default. INGESTION_MODE=live requires ALLOW_LIVE_SOURCES=true and a separately enabled official source. No network fallback. The fixture batch must yield several genuinely different original stories and multiple reports of one event. Preserve deterministic manual initial, duplicate, read-0700 and change commands on clean databases. Use the same pipeline for both. Order by publication with material changes and duplicate handling under a transaction. Record health in sources and ingestion_runs without preserving raw feeds. Log only static reasons. Never store disallowed material. See [policy](sources.md).

Include at least one engaging synthetic story in each seeded topic, with English and Brazilian Portuguese synthesis, citations and short summaries. Use a mix of reported, disputed and open questions. Keep topic slugs stable. Set synthetic explicitly. Keep Route 24 easy to find, with 08:15 and 08:35 unchanged and the same evidence identities.

## Analysis

Own backend/src/analysis.rs, analysis/, tests/providers.rs and backend/PROVIDERS.md. Keep the existing function analyze(story, request) for the first milestone. Use existing common dto types, sqlx::PgPool and thin HTTP-independent functions. Expose the following interface for the lead to wire into Axum.

- `async fn settings(pool: &PgPool, reader: &str) -> Result<ProviderSettings, ProviderError>`
- `async fn save(pool: &PgPool, reader: &str, input: ProviderInput) -> Result<ProviderSettings, ProviderError>`
- `async fn clear(pool: &PgPool, reader: &str) -> Result<(), ProviderError>`
- `async fn analyze_for(pool: &PgPool, reader: Option<&str>, story: &Story, request: &AnalysisRequest, lang: &str) -> Result<Analysis, ProviderError>`
- Public ProviderInput (Deserialize), ProviderSettings (Serialize) and ProviderError with safe status(), code(), message() returning u16 and static string slices. No plaintext secrets in Debug.

Use deterministic / local-v1 by default. AI_ENCRYPTION_KEY is a base64-encoded random 32-byte server secret. Without it, disable persisted keys and personal context but allow ephemeral deterministic analysis. Credentials and saved context use separate authenticated envelopes bound to reader, field and destination. Context is only shared when explicitly present and consented to on this request. A stored profile is an editable suggestion. It never implicitly enters a prompt. ALLOW_EXTERNAL_AI defaults to false. AI_BASE_URL is a server-controlled HTTPS base ending in /v1. Disallow redirects, unsafe destinations and credential-bearing URLs. Only explicit, consented, revision- and configuration-matched requests may use the external provider. Reject disallowed source policies. Keep tests offline, using a local test-only HTTP server for provider behavior.

## Browser and desktop

The website owns frontend/ only. Use relative /api/v1 requests, credentialed same-origin sessions, X-Tellurium-Client: 1 on writes and a lang query where documented. For authenticated analysis, present the actual provider, model and destination before consent. Send the revision, provider and model with each request. Clear context and results on identity or story changes, sign-out or consent changes. No local/session storage of credentials, context, account data or API responses. An anonymous theme and language choice may persist. Never cache /api/ with a service worker.

The native host consumes the same web production bundle. The lead will connect a narrowly scoped desktop transport at the web request boundary once the browser integration is stable. Keep browser fetch and external citation opening in named adapters. No desktop imports in core UI. Preserve web history routing for deep links. Use the local satellite identity and original visual reporting, keep /stories/route-24 functional.

## Ownership of cross-module changes

The lead owns contracts/, backend/migrations/, Cargo.toml, Cargo.lock, src/lib.rs, src/dto.rs, infrastructure, shared transport and root docs. Request additions before editing these files. Unit tests may live in the owned modules. Test PostgreSQL writes in an isolated schema and document any integration needs. Never silently skip persistence tests.
