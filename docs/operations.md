# Local release operations

Tellurium 0.1.0 is a local release. These instructions prepare a private local
installation or an isolated verification environment.
Use the reviewed source policies and fixture mode. Storage, display and AI
permission are separate and must not be inferred from a reachable source URL.

The [account security guide](account-security.md) covers verified signup, recovery, local mail and proxy settings.

## Native integrated checks

Install Rust stable with rustfmt and Clippy, Node 24 LTS or later, npm, Chromium,
and PostgreSQL 18. Create a dedicated database named `integration` and provide its
connection string through your shell's private secret manager as `DATABASE_URL`.
Use a loopback host and an explicit port in the URI. The test runner accepts
only an optional `sslmode` query parameter and sets its own search path.
The test role needs CREATE SCHEMA and ownership of its own schemas. Never point
this suite at an application or production database, print the URL, put it on a
command line, or commit it. The default suite leaves this PostgreSQL instance running. For a self-contained browser or HTTP check, [the optional temporary database](../tests/README.md#disposable-postgresql) avoids manual setup. Standalone Rust tests still require a dedicated database URL.

Run the following from the repository root in PowerShell. Use `npm` on Linux.

```powershell
npm.cmd ci --prefix contracts
npm.cmd ci --prefix frontend
npm.cmd ci --prefix tests
Push-Location tests
npm.cmd exec playwright -- install chromium
Pop-Location
$env:CARGO_BUILD_JOBS = 4
npm.cmd test --prefix tests
```

On Linux install browser system libraries using `npx playwright install
--with-deps chromium` from `tests/`. `npm test` builds all Rust binaries and the
production frontend, runs both real HTTP regressions in order (timetable first),
then the real Chromium journey. It supplies `TEST_API_URL`, an isolated
`search_path`, `BIND_ADDR=127.0.0.1:18187`, and `TELLURIUM_API_PORT=18187`. The
production preview uses 4187. The runner refuses occupied ports and leaves existing listeners alone. Avoid concurrent runs in this checkout because ports and build
outputs are deliberately exclusive.

`ALLOW_LIVE_SOURCES=false`, `INGESTION_MODE=fixtures` and local HTTP session
settings are enforced by the runner. Application logs and browser captures are
disabled. Do not enable tracing or dump
environment variables while investigating this suite.

The runner uses `integration_<32 random hex characters>` with no public-schema
fallback. HTTP and browser phases get fresh contents only within that owned
schema. Normal success and assertion failures remove it and stop owned API/web
children. An OS kill or machine shutdown may leave it behind. Use the printed
schema identifier and verify ownership before manually removing exactly that
schema from `integration`. Never reset shared tables or remove schemas by a broad
prefix match.

Use the same private `DATABASE_URL` for these additional quality checks.

```powershell
cargo fmt --manifest-path backend/Cargo.toml --all -- --check
cargo clippy --locked --manifest-path backend/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path backend/Cargo.toml
cargo build --locked --manifest-path backend/Cargo.toml --bins
npm.cmd test --prefix contracts
npm.cmd run check:api --prefix frontend
npm.cmd run lint --prefix frontend
npm.cmd run format:check --prefix frontend
npm.cmd test --prefix frontend
npm.cmd run build --prefix frontend
npm.cmd run test:browser --prefix frontend
npm.cmd run check:workflows --prefix tests
npm.cmd run test:guard --prefix tests
npm.cmd run test:tour --prefix tests
```

The frontend browser suite uses mocked responses and its own configured preview;
the independent `tests/` suite proves real persistence and process integration.
Both run in CI. Follow the [timetable guide](timetable.md) to try the same stages interactively.

## Upgrading from built-in analysis

Before switching an existing installation, use account export in the previous
release if a reader wants a copy of their saved analysis context. Provider keys
are write-only. Manage or revoke them through the provider. Take and verify an
encrypted backup of the pre-upgrade database. Preserve the matching provider
encryption key in the secret manager for the agreed recovery period.

Update the API, worker and browser shell together. Have PWA readers activate the
updated shell and install a matching Windows reader for native use. Earlier
clients still show in-app analysis controls whose routes this API removes. The
new release uses the [read-only assistant endpoint](assistant.md).

Migration 0019 assigns story numbers and preserves the legacy provider rows and
budgets. To roll back, restore the verified pre-upgrade archive to a separate
private database and use the matching previous binaries and key. Follow the
[restore and validation runbook](recovery.md#restore-and-validation) before
cutover. Provider data retirement is a separate operation.

## Retiring legacy provider data

Usual startup and plain `migrate` apply through 0019. An installation can
upgrade and remain on 0019 while it retains legacy data. Migration 0020 drops
the two legacy analysis tables only when both are empty.

1. Notify affected readers and resolve their export requests before approving
   retirement. If analysis is already unavailable, follow the
   [legacy context export procedure](recovery.md#recovering-legacy-analysis-context).
   Record the installation owner's approval and retention decision.
2. Stop application processes and other database activity, including backup
   jobs and open read transactions. Take and verify an encrypted pre-retirement
   backup. Rehearse its restore in quarantine with plain `migrate` and confirm
   the two legacy tables and their counts. Preserve the archive and matching
   keys until their agreed expiry.
3. Review only aggregate counts in `provider_settings` and `analysis_budgets`.
   An authorized database operator can remove the approved rows in a separate
   maintenance transaction. Defer retirement if any row still requires
   retention.
4. Run `migrate --retire-provider-data` as the database owner. For Compose,
   keep the database running and use the command below. The command applies
   0020 in one transaction. Each lock request has a three-second timeout.
   If a lock times out, identify the concurrent session and retry after it
   closes. If legacy rows remain, return to the retention decision in step 3.

```sh
docker compose run --rm --no-deps api migrate --retire-provider-data
```

Check migration 0020 in the ledger, then start the API and worker and verify
the reader and MCP with both permitted and excluded stories. For rollback
after 0020, restore the verified pre-retirement archive into a separate
private database and use plain `migrate`. Follow the
[restore runbook](recovery.md#restore-and-validation) and reapply approved
retirement and account deletion decisions before cutover.

## Dedicated Compose installation and smoke

Use the [private release rehearsal](private-release.md) for the disposable
HTTPS topology, incident checks and release decision criteria.

See [mobile verification](mobile-verification.md) for PWA update rehearsal and
the physical device matrix.

Use a Linux Docker Engine with a current Compose plugin. Use a new private checkout and a
dedicated Compose project so its generated credentials and volume cannot collide
with an existing installation. Run these commands from that checkout.

```sh
export COMPOSE_PROJECT_NAME=tellurium-local-review
export WEB_PORT=4187 DB_PORT=55438
export INGESTION_MODE=fixtures ALLOW_LIVE_SOURCES=false
node scripts/init-env.mjs
docker compose config --quiet
docker compose up --wait --wait-timeout 240 --build
node tests/compose-smoke.mjs
```

The generator preserves an existing `.env`. A fresh checkout is essential for
fresh credentials. Keep `.env` private. Never print resolved Compose configuration,
raw service logs or environment files. Docker build inputs deliberately exclude
tests. Production builds must not require test directories or npm packages.

Open `http://127.0.0.1:4187` locally. The smoke verifies API health through the
web reverse proxy, worker-populated synthetic stories, one Route 24 story with
the expected revision/evidence, `/stories/route-24` fallback, JS/CSS assets,
manifest, icons and worker script. It does not expose the API or database publicly.
The independent Chromium suite remains the interaction check.

In CI only, a separate check runs with 60-second fixture cycles. It creates a synthetic reader through Nginx, saves and acknowledges the story, stops the web and API processes, and waits for three more successful source attempts in PostgreSQL. It verifies the cookie, language, bookmark, cursor, timeline and evidence after restarting those processes. The script refuses to stop ordinary local installations. The shipped worker default remains 900 seconds.

For a disposable smoke project only, remove its own containers and volume with
`docker compose down --volumes --remove-orphans` in the same shell and checkout.
For a persistent installation, use `docker compose down` without `--volumes` and
follow the [backup and recovery runbook](recovery.md) before upgrades. Restore into a separate private database and verify there before
replacing a local installation. Ordinary forward migrations run on service
startup. Provider retirement is an explicit maintenance operation. There is no
automatic rollback. No public launch, DNS or deployment is part of this CI.

## CI and native desktop

`.github/workflows/verify.yml` runs on pushes to `main`, pull requests and
manual dispatch. It uses standard hosted Linux/Windows runners, read-only
repository contents, SHA-pinned checkout/setup-node actions, Rust stable and Node
24 LTS. It needs no secrets, paid runners, deployment environment or additional
approval. The CI PostgreSQL service trusts only its disposable, loopback-published
test connection. API/web tests use 18187/4187. Compose has a separate job, unique
project and fresh volume, using database port 55438.

The Windows job requires the desktop manifest and lockfiles.
It builds `frontend/`, installs `desktop/` dependencies, checks native fmt/clippy/
tests using `src-tauri/Cargo.toml`, builds NSIS with `npm run tauri -- build
--bundles nsis -- --locked`, and verifies an installer under
`desktop/src-tauri/target/release/bundle/nsis/*.exe`. It uploads and publishes
nothing. See [the Windows reader check](../tests/README.md#windows-application) for a separate, interactive WebView2 validation.
