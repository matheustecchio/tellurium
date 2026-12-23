# Backend core

Rust stable API with PostgreSQL persistence, opaque cookie sessions, preferences and isolated reader state. Source ingestion and provider implementations remain independent modules owned by their respective workstreams. The shared OpenAPI contract and numbered migrations are lead-owned.

## Local setup

Install Rust stable and PostgreSQL 18. Create a dedicated empty development database and set `DATABASE_URL` in the shell using your local secret manager. Never print or commit the connection string. The database role needs schema creation permission for the PostgreSQL tests. Run these commands from `backend/`:

```powershell
cargo run --bin fixture -- initial
cargo run --bin fixture -- read-0700
cargo run --bin fixture -- duplicate
cargo run --bin fixture -- change
cargo run --bin api
```

All binaries apply existing numbered migrations automatically. The API binds `127.0.0.1:8080`; set `BIND_ADDR` to another listener when necessary. Stop the API with Ctrl+C. `SESSION_SECURE=true` adds Secure to session cookies for HTTPS; the local HTTP default is false. Startup rejects invalid values for `SESSION_SECURE` or `ALLOW_LIVE_SOURCES` rather than silently accepting a misspelled boolean. Use a same-origin frontend proxy; the API does not enable CORS. This milestone is a local release, without a public deployment.

The fixture command `read-0700` acknowledges revision 1 for the CLI-only `demo` account. It never signs in or changes a browser reader. Each signed-in reader must acknowledge the revision actually rendered. The integration lead connects the optional fixture reader override. A clean dedicated database or temporary schema is needed to repeat the complete demonstration from revision 1; fixtures never reset existing data.

## Accounts and requests

`POST /api/v1/auth/register` accepts email, password (12–128 characters), display_name (1–80 characters), locale (`en` or `pt-BR`) and theme (`system`, `light`, `dark`). It creates an ordinary account and returns the user with a new session cookie. `POST /api/v1/auth/login` takes email and password. `GET /api/v1/session` returns `{ "user": null }` for guests and the signed-in user otherwise. `PUT /api/v1/account` updates the three preference fields. `POST /api/v1/auth/logout` revokes the presented session and clears the cookie; it also succeeds for guests.

Every write, including register, login, logout and analysis, requires `X-Tellurium-Client: 1`. Cross-site browser writes identified by Fetch Metadata are rejected. Responses, including errors and public reporting, use `Cache-Control: private, no-store`. Cookies are host-only, HttpOnly, SameSite=Lax, Path=/, with a 24-hour absolute expiry. Tokens contain 32 random bytes; PostgreSQL stores only a SHA-256 token digest. Login issues a fresh token and revokes an existing presented token for that account. At most ten active sessions per account are retained. Expired sessions are rejected and pruned on that account's next login. Passwords use salted Argon2id defaults from the established library inside `spawn_blocking`; password buffers used by the hash job are zeroized. Blocking work holds its permit even if the request disconnects.

Authentication limits are deliberately bounded for the single-process local release: ten attempts per normalized email digest per ten minutes, sixty total attempts per minute, at most 1,024 in-memory identity buckets and two simultaneous password jobs. Exhaustion returns sanitized `429` JSON with Retry-After. Counters include successful requests and reset on process restart; deployments with multiple API instances would need a shared limiter. Unknown accounts and the CLI demo identity perform the same type of password work and return the same invalid-credentials message. No first account becomes an administrator. No account credentials or session tokens are logged.

Promote an existing ordinary account from a trusted local shell only:

```powershell
cargo run --bin admin -- reader@example.invalid
```

The command refuses missing accounts and the `demo` account; it never creates an account. There is no public privilege-grant route.

## Discovery and reader state

Guests can read public stories, topics, source registry status and standalone evidence, with null read cursors and no bookmark or follow state. Guests can request deterministic analysis with the write header. Personal writes and `following`, `bookmarks` and `history` views require a session. Reads, bookmarks and follows always use the server-resolved account, never a request-supplied reader id.

`GET /api/v1/stories` supports `q` (up to 120 characters), `topic`, `view`, `limit` (1–100, default 30), `offset` (0–10,000, default 0) and `lang` (`en` or `pt-BR`). Search is literal case-insensitive substring matching over the English and Portuguese title and summary; wildcard characters and SQL fragments remain data. `home` ranks followed topics before change recency. `latest` sorts by change recency; `following` filters to followed topics. `history` sorts by last acknowledged read and `bookmarks` by save time, with stable id tie breaking after change recency. `PUT /topics/{id}/follow` and `PUT /stories/{id}/bookmark` accept `{ "enabled": true|false }`. Re-saving an existing bookmark preserves its save time.

Story and evidence requests support `lang`. Each localized story, timeline and evidence text field independently falls back to English; publisher names and evidence identities remain unchanged. Story details use one repeatable-read transaction for summary, timeline and evidence. All reporting, including saved views and standalone evidence, is gated by `visible_stories`. Pausing intake preserves reporting; withdrawal of a required display/storage policy hides the whole derived story and its evidence. Analysis respects the separate AI permission.

`PUT /api/v1/stories/{id}/read` accepts only `{ "revision": <rendered revision> }`. Acknowledgements are serialized with material story updates, reject future/nonpositive revisions and never regress the cursor. Repeating the current reader revision refreshes history without changing facts; acknowledging an older reader revision changes neither cursor nor history. The unread count is zero until a first explicit acknowledgement. GET requests never acknowledge. Duplicate ingestion leaves cursors and the material timeline unchanged.

The source registry returns the exact policy and health fields in the contract, with upstream diagnostic text replaced by a static message. Only an authenticated administrator may toggle a source. Enabling requires approved storage/display policy; official sources also require `ALLOW_LIVE_SOURCES=true`. Pending discovery sources cannot be enabled. An administrator may always pause intake; policy permissions are migration-owned.

## Integration interfaces

Core changes are confined to `api.rs`, `api/`, `db.rs`, `db/`, `bin/api.rs`, `bin/admin.rs`, `tests/accounts.rs`, `tests/timetable.rs` and this file. New account DTOs live in `db::accounts`; shared story DTOs, dependencies, migrations, fixtures and analysis implementations are unchanged.

The lead can wire provider routes and replace the thin HTTP analysis handler using these exported interfaces:

```rust
pub fn api::router(pool: sqlx::PgPool) -> axum::Router;
pub async fn api::session(pool: &PgPool, headers: &HeaderMap)
    -> Result<Option<db::accounts::User>, api::Problem>;
pub async fn api::require_session(pool: &PgPool, headers: &HeaderMap)
    -> Result<db::accounts::User, api::Problem>;
pub fn api::payload<T>(input: Result<Json<T>, JsonRejection>)
    -> Result<T, api::Problem>;
pub async fn api::story_for(pool: &PgPool, headers: &HeaderMap, id: &str, lang: &str)
    -> Result<dto::Story, api::Problem>;
pub async fn db::story_for(pool: &PgPool, reader: Option<&str>, id: &str, lang: &str)
    -> Result<Option<dto::Story>, sqlx::Error>;
pub async fn db::read_for(pool: &PgPool, reader_id: &str, id: &str,
    revision: i32, at: DateTime<Utc>) -> Result<Option<bool>, sqlx::Error>;
```

`api::Problem(StatusCode, &'static str, &'static str)` implements IntoResponse and sanitized conversion from SQLx errors; `Problem::new` is public. `api::Language` is Deserialize, defaults to English and exposes `checked()`. `db::accounts::User` has public id, email, display_name, locale, theme and is_admin fields. `db::connect` remains compatible, and `db::read` delegates only to the fixture demo reader. `db::list` and `db::story` now use guest state. `None` in reader-aware DB methods is a guest, not the demo identity. Call `require_session` before personal DB operations.

`/provider` remains unwired for lead integration. The initial analysis function stays callable and the current handler preserves local deterministic analysis, consent, source-policy and revision/configuration checks. Provider storage and external analysis belong to the separate provider module; this core branch makes no external model calls. Shared registry/ingestion/provider dependencies reserved in the manifest can produce unused-dependency warnings before integration and were not removed.

## Verification

With `DATABASE_URL` configured for a dedicated test database, from `backend/`:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --test accounts --test timetable
cargo test
cargo build
```

Tests require real PostgreSQL and never silently skip persistence checks. They create isolated `test_accounts_<pid>` and `test_m1_<pid>` schemas and drop only those schemas on success. A failed assertion can leave a test schema for investigation. Migrations and tests never reset public tables. Use at most two compile jobs on the shared development machine (`CARGO_BUILD_JOBS=2`).

The tests cover two account cookie sessions, preferences, salted password storage, hashed tokens, expiry/revocation/rotation, guest privacy, supplied identity/administrator fields ignored, header enforcement, bounded authentication attempts, follows and home ranking, literal search, pagination, ordered history/bookmarks, localized fallback, exact stale/future acknowledgements, source controls and rights withdrawal. The M1 timetable test retains concurrent duplicate replay and replay of `initial` after `change`, citation resolution, context consent and distinct conservative interpretations without profile echo. Unit tests verify account input bounds and throttle-window exhaustion and expiry. The frontend integration lead should run two real browser contexts after wiring the signed-in UI; the core tests exercise separate cookie jars directly through Axum with PostgreSQL.


Verified locally on 2026-12-23 with Rust 1.100.1, SQLx 0.9.1 and PostgreSQL 18: formatting, clippy, two unit tests, both PostgreSQL integration journeys, build, all four legacy fixture commands and live HTTP checks passed. Live checks used two independent cookie jars, promoted an existing synthetic account through the admin binary, verified source pause/resume and logout isolation, and inspected Secure cookies under HTTPS configuration. The API smoke process was stopped without stopping the shared PostgreSQL server.
