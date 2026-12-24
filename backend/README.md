# Backend milestone 1

Rust stable modular API and local synthetic timetable harness. No external provider, ingestion network access, authentication, deployment or public fixture mutations are included. All HTTP requests use the development reader `demo`. Do not expose this development API publicly.

## Setup

Install Rust stable and PostgreSQL 18. Create a dedicated empty development database and set `DATABASE_URL` in the shell to its PostgreSQL connection string using your local secret manager. Never commit or print credentials. The database role needs schema creation permission for integration tests. Run every command below from `backend/`. Both binaries apply `migrations/` automatically; migrations are owned by integration.

```powershell
cargo run --bin fixture -- initial
cargo run --bin fixture -- read-0700
cargo run --bin fixture -- duplicate
cargo run --bin fixture -- change
cargo run --bin api
```

The API binds `127.0.0.1:8080`. Use a second shell for subsequent fixture commands while the API runs. Start with `initial`, inspect or record revision 1, then add `duplicate` and `change` to observe the scenario interactively. `read-0700` is a fixture-only clock-controlled acknowledgement of revision 1, never a public endpoint. Re-running fixture commands preserves existing facts and acknowledgements. A new complete demonstration needs a fresh dedicated database, not a destructive reset command.

```powershell
Invoke-RestMethod http://127.0.0.1:8080/api/v1/health
Invoke-RestMethod http://127.0.0.1:8080/api/v1/stories
Invoke-RestMethod http://127.0.0.1:8080/api/v1/stories/route-24
Invoke-RestMethod http://127.0.0.1:8080/api/v1/evidence/route-24-change
Invoke-RestMethod -Method Put -Uri http://127.0.0.1:8080/api/v1/stories/route-24/read -ContentType application/json -Body '{"revision":2}'
Invoke-RestMethod -Method Post -Uri http://127.0.0.1:8080/api/v1/stories/route-24/analysis -ContentType application/json -Body '{"context":"I need to arrive by 09:00","consent":true}'
```

## Verification

With `DATABASE_URL` configured:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build
```

`cargo test` intentionally fails without a reachable PostgreSQL database; it never silently skips persistence checks. The integration test creates a uniquely named temporary schema in that database, migrates it, tests the Axum router with real PostgreSQL, and drops only that schema on success. A failed assertion can leave a `test_m1_*` schema for investigation. It does not erase public tables. Tests cover baseline, duplicate sources, concurrent replay, replay of the initial bulletin after change, exact and monotonic acknowledgements, future revision rejection, evidence resolution, context consent and length validation, identical facts across interpretations, and absent fixture routes.

## Module notes and boundaries

- `dto`: contract wire types; `api`: HTTP routing, bounded JSON extraction and sanitized errors.
- `db`: pool, migrations and reader persistence; detail responses use a repeatable-read transaction so facts, revision and citations form one snapshot.
- `seed`: explicitly permitted fictional evidence; `ingestion`: atomic application separated from the CLI. An advisory transaction lock serializes creation and updates, evidence identity prevents replay, and older bulletins cannot roll back current facts. Distinct publishers determine source count. Duplicate evidence never creates a material revision or advances the reader.
- `analysis`: deterministic interpretation only, no network or model calls; only explicitly supplied, consented context is used, never persisted. Reported facts and reader state are never modified. Arrival times remain unknown. Context is untrusted text, not instructions.
- `bin/api` and `bin/fixture`: separate runtime entry points. Invalid configuration errors do not reveal connection strings or SQL diagnostics.

M1 exposes no bookmarks mutation or accounts: `bookmarked` is false. A first visit has zero unread entries and a null read cursor until explicit acknowledgement; GET requests never acknowledge. Evidence URL destinations are fixed local read-only records. No CORS configuration is needed for the same-origin frontend proxy. No contract or migration adjustments were required.

Toolchain verified: Rust 1.100.1 stable, SQLx 0.9.1 (PostgreSQL, Tokio, chrono, macros and migrations; default features disabled). Departure event timestamps are March 17 UTC, separate from March 16 publication timestamps. Deterministic context categories support commuter and cycling terms in English and Portuguese, without echoing supplied profile text.
