# Backend core

Rust stable API with PostgreSQL persistence, opaque cookie sessions, preferences and isolated reader state. Ingestion and the reader API share the persistence layer through distinct modules. The shared OpenAPI contract and numbered migrations are lead-owned.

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

The fixture command `read-0700` acknowledges revision 1 for the CLI-only `demo` account by default. In a disposable test database, `FIXTURE_READER_ID` lets the contract runner target a registered test reader. The HTTP API always resolves the reader from the session. Use a clean database or temporary schema for a complete demonstration starting at revision 1. Fixtures never reset existing data.

## Accounts and requests

`POST /api/v1/auth/register` accepts email, password (12–128 characters), display_name (1–80 characters), locale (`en` or `pt-BR`) and theme (`system`, `light`, `dark`). It creates an ordinary account and returns the user with a new session cookie. `POST /api/v1/auth/login` takes email and password. `GET /api/v1/session` returns `{ "user": null }` for guests and the signed-in user otherwise. `PUT /api/v1/account` replaces the three preference fields. `PATCH /api/v1/account` updates only the supplied fields, so changes from separate tabs or devices preserve other preferences. `POST /api/v1/auth/logout` revokes the presented session and clears the cookie; it also succeeds for guests.

Every write, including register, login and logout, requires `X-Tellurium-Client: 1`. The read-only [assistant endpoint](../docs/assistant.md) takes its messages by POST without this header, ignores cookies and refuses any request with an `Origin`. Cross-site browser writes identified by Fetch Metadata are rejected. Responses, including errors and public reporting, use `Cache-Control: private, no-store`. Cookies are host-only, HttpOnly, SameSite=Lax, Path=/, with a 24-hour absolute expiry. Tokens contain 32 random bytes; PostgreSQL stores only a SHA-256 token digest. Login issues a fresh token and revokes an existing presented token for that account. At most ten active sessions per account are retained. Expired sessions are rejected and pruned on that account's next login. Passwords use salted Argon2id defaults from the established library inside `spawn_blocking`; password buffers used by the hash job are zeroized. Blocking work holds its permit even if the request disconnects.

Authentication limits are deliberately bounded for the single-process local release: ten attempts per normalized email digest per ten minutes, sixty total attempts per minute, at most 1,024 in-memory identity buckets and two simultaneous password jobs. Exhaustion returns sanitized `429` JSON with Retry-After. Counters include successful requests and reset on process restart; deployments with multiple API instances would need a shared limiter. Unknown accounts and the CLI demo identity perform the same type of password work and return the same invalid-credentials message. No first account becomes an administrator. No account credentials or session tokens are logged.

Promote an existing ordinary account from a trusted local shell only:

```powershell
cargo run --bin admin -- reader@example.invalid
```

The command refuses missing accounts and the `demo` account; it never creates an account. There is no public privilege-grant route.

## Discovery and reader state

Guests can read public stories, topics, source registry status and standalone evidence, with null read cursors and no bookmark or follow state. Personal writes and `following`, `bookmarks`, `updates` and `history` views require a session. Reads, bookmarks and follows always use the server-resolved account, never a request-supplied reader id.

`GET /api/v1/stories` supports `q` (up to 120 characters), `topic`, `view`, `limit` (1–100, default 30), `offset` (0–10,000, default 0) and `lang` (`en` or `pt-BR`). Search is literal case-insensitive substring matching over the English and Portuguese title and summary; wildcard characters and SQL fragments remain data. `home` ranks followed topics first, then stories with unread developments and material recency. `updates` selects previously read stories with a higher revision. `latest` sorts by change recency; `following` filters to followed topics. `history` sorts by last acknowledged read and `bookmarks` by save time, with stable id tie breaking after change recency. `PUT /topics/{id}/follow` and `PUT /stories/{id}/bookmark` accept `{ "enabled": true|false }`. Re-saving an existing bookmark preserves its save time.

Story and evidence requests support `lang`. Each localized story, timeline and evidence text field independently falls back to English; publisher names and evidence identities remain unchanged. Story details use one repeatable-read transaction for summary, timeline and evidence. All reporting, including saved views and standalone evidence, is gated by `visible_stories`. Pausing intake preserves reporting; withdrawal of a required display/storage policy hides the whole derived story and its evidence. Each story has a permanent public `number` and may have a structured `article` in both languages.

`PUT /api/v1/stories/{id}/read` accepts only `{ "revision": <rendered revision> }`. Acknowledgements are serialized with material story updates, reject future/nonpositive revisions and never regress the cursor. Repeating the current reader revision refreshes history without changing facts; acknowledging an older reader revision changes neither cursor nor history. The unread count is zero until a first explicit acknowledgement. GET requests never acknowledge. Duplicate ingestion leaves cursors and the material timeline unchanged.

The source registry returns the exact policy and health fields in the contract, with upstream diagnostic text replaced by a static message. Only an authenticated administrator may toggle a source. Enabling requires approved storage/display policy; official sources also require `ALLOW_LIVE_SOURCES=true`. Pending discovery sources cannot be enabled. An administrator may always pause intake; policy permissions are migration-owned.

## Persistence and modules

The API, CLI and [independent worker](INGESTION.md) run the same forward migrations. Add each numbered SQL file to `src/migrations.rs`, preserving the names and checksums of previous files. The parity test compares every embedded migration with SQLx's filesystem loader. SQLx features are scoped to PostgreSQL, including its `time` mapping. JSON dates use RFC 3339 in UTC. A date-only observation retains its source date.

See the [API contract](../contracts/openapi.yaml) for exact request and response types.

## Verification

With `DATABASE_URL` configured for a dedicated test database, from `backend/`:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --test accounts --test timetable
cargo test
cargo build
```

Tests require PostgreSQL and never silently skip persistence checks. They use independent random `test_<hex>` schemas and drop only their own schema on success. A failed assertion may leave a schema for investigation. Use a disposable test database.

Coverage includes two readers, sign-in, expiry, logout, preferences, source policy, public numbers, articles, the assistant endpoint, localized fallback, exact revision acknowledgement, concurrent coverage and the fixture worker. For real HTTP checks, see [contract regressions](../contracts/README.md).
