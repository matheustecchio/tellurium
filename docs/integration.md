# Integration boundaries for 0.1.0

## Shared interfaces

The integration lead owns [OpenAPI](../contracts/openapi.yaml), [migrations](../backend/migrations), common DTOs and manifests, transport changes and release verification. Propose shared interface changes before editing consumers. Update the schema first, regenerate `frontend/src/api-schema.d.ts` with `npm run generate:api --prefix frontend`, then run both contract and client checks. Breaking changes require an explicit compatibility plan.

| Owner | Implementation | Integration surface |
| --- | --- | --- |
| Reader accounts | `backend/src/api.rs`, `api/`, `db.rs`, `db/`, `bin/api.rs`, `bin/admin.rs` | `router(pool)`, session resolution, snapshot reads, follows, bookmarks, public and private feeds |
| Ingestion | `backend/src/ingestion.rs`, `ingestion/`, `seed.rs`, `bin/fixture.rs`, `bin/worker.rs`, `backend/fixtures/` | `Report`, `ingest_reports`, `cycle`, registry health and synthetic records |
| Analysis | `backend/src/analysis.rs`, `analysis/` | `AnalysisProvider`, `settings`, `save`, `clear`, `analyze_for` and sanitized `ProviderError` |
| Web | `frontend/` | Generated API types, React routes, translations, offline shell, browser tests |
| Desktop | `desktop/` with the shared `frontend/src/native.ts` adapter | Packaged Vite assets, `api_request`, `open_external` |
| Verification | `tests/`, `.github/workflows/`, `docs/operations.md` | Dedicated schema, independent HTTP, Chromium, desktop and container checks |

## Database evolution

Apply forward-only SQL files. Add each new entry to `backend/src/migrations.rs`. An automated parity test verifies embedded steps against the SQLx directory loader. The API, worker and operator binaries migrate at startup. Never alter an applied file.

| Version | Responsibility |
| --- | --- |
| 0001 | Stories, material developments, source evidence and the initial read cursor |
| 0002 | Accounts, private sessions, topics, follows, bookmarks and read ownership. Preserves the CLI-only demonstration identity |
| 0003 | Source policy, health, attempt history, localized synthesis and the visibility view |
| 0004 | Encrypted model settings per reader |
| 0005 | Per-reader external attempt budget |
| 0006 | Cited observations, fixture backfill and date-only source metadata |
| 0007 | Provider key version shared by both encrypted fields. Existing rows start at version 1. |
| 0008 | Source review expiry, restrictions, audit decisions, retired story IDs and restoration quarantine |
| 0009 | Durable worker attempts, exclusive source leases and policy version fencing |
| 0010 | Verified contact timestamp, purpose-bound challenges and database account limits |

## HTTP and reader state

The API uses snake case and UTC RFC 3339 timestamps. A date-only flag preserves source precision. Use `lang=en` or `lang=pt-BR` on localized routes. Read and write ownership comes from the opaque session. Guests can read public stories and request local interpretation. Account-specific feeds, writes and settings require authentication. Every write includes `X-Tellurium-Client: 1`. There is no cross-origin credential mode. Responses set `Cache-Control: private, no-store`. Use secure session cookies for HTTPS.

`PUT /api/v1/stories/{id}/read` acknowledges only the revision rendered. `GET /api/v1/stories?view=updates` selects previously read stories with material developments. The timestamp of the last acknowledgement is separate from the revision. See [the timetable](timetable.md) for executable acceptance criteria.

## Worker and analysis

The [worker](../backend/INGESTION.md) and fixture CLI share the normalization and evidence path. The default edition uses `INGESTION_MODE=fixtures`. Official mode additionally requires operator flags and an enabled, reviewed source. The [registry](sources.md) controls storage, display and model use independently.

The browser presents the actual model and destination before consent. Changing context clears the previous result and consent. The client submits only the reviewed text, rendered revision, provider, model and, for external requests, the exact disclosed endpoint. The server verifies the endpoint without routing to user input. The [provider guide](../backend/PROVIDERS.md) describes the storage key, model response validation and attempt budget.

## Validation

Read [operations](operations.md) before running tests. Start from the same signed baseline in independent worktrees. Keep every PostgreSQL test isolated. Use a separate production build and the actual server for integration checks. Validate local changes before merging them into the integration branch. Run the entire stack again after shared changes. See [verification](review.md) for evidence and [the follow-up list](https://github.com/matheustecchio/tellurium/issues/10) for release gates.

## Review order

The first pair of worktrees shared `94fdbff`. They proved [the timetable case](timetable.md) before the scope expanded. The next four worktrees shared `742fcad`. Desktop and independent verification started from `b059d57` after the web and API worked together. Separate sessions used isolated Git worktrees. The build, server and tests require no orchestration software.

| Worktree relative to the coordinator checkout | Branch | Reviewed contribution |
| --- | --- | --- |
| `feat-backend-core/` | `feat/backend-core` | `fc3d0bf`, then `ccfef97` |
| `feat-frontend/` | `feat/frontend` | `6862e36`, then `fee6fa9` |
| `feat-ai-providers/` | `feat/ai-providers` | `cc8a2e3` |
| `feat-news-ingestion/` | `feat/news-ingestion` | `3c04935` |
| `feat-desktop/` | `feat/desktop` | `bd65073` |
| `test-integration/` | `test/integration` | `9ae8fab` |

The coordinator added the shared contracts, migrations, transport wiring, infrastructure and further regressions in the integrated checkout. The table records the original dependency order. Each review started from the preceding branch. After a predecessor merged, the next PR targeted `main` and incorporated the verified fixes from the preceding review. Merge commits preserve that ancestry.

For future stacks, inspect unresolved reviews and the new diff after every base change. Test the combined tree before merging through GitHub. Check that the result matches the tested tree and that the reviewed head is a parent of the merge. Run the [release checks](operations.md) on the final PR and on `main`. Keep each branch until all dependent reviews have a new base.

| Review | Head | Focus |
| --- | --- | --- |
| [#8](https://github.com/matheustecchio/tellurium/pull/8) | `feat/timetable` | Initial vertical slice |
| [#9](https://github.com/matheustecchio/tellurium/pull/9) | `review/accounts` | Shared contracts, accounts and reader state |
| [#17](https://github.com/matheustecchio/tellurium/pull/17) | `review/analysis` | Credential storage and consent |
| [#18](https://github.com/matheustecchio/tellurium/pull/18) | `review/ingestion` | Policy-aware ingestion and evidence |
| [#19](https://github.com/matheustecchio/tellurium/pull/19) | `review/web` | Reader, PWA, runtime and cross-module behavior |
| [#24](https://github.com/matheustecchio/tellurium/pull/24) | `review/desktop` | Tauri and native transport |
| [#25](https://github.com/matheustecchio/tellurium/pull/25) | `build/mvp` | Integrated tests, hardening, CI and release notes |
