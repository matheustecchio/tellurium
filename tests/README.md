# Independent integrated verification

This separate npm package exercises the real PostgreSQL database, API binaries,
fixture ingestion worker and production frontend. The browser guard rejects
off-origin requests. Same-origin requests reach the real services. The default
run uses synthetic reporting, deterministic analysis and a loopback model mock.
The optional qualification run connects to an explicitly chosen loopback runtime.

Follow [operations](../docs/operations.md) for setup and commands and
[review](../docs/review.md) for the observed results and unverified environments.
Run `npm ci` in this directory and install Chromium with
`npx playwright install chromium` (`--with-deps` on Linux). Node 24 LTS is the CI
runtime. The committed lockfile belongs to this package, independently of frontend.

By default, `npm test` requires `DATABASE_URL` pointing to the dedicated `integration`
database on loopback with schema creation rights. Supply the host and port in the
authority of the URI. The only optional query parameter is one `sslmode`. The
runner rejects connection overrides and sets its own search path for both clients.
Alternatively, `npm test -- --local-db` starts
a temporary PostgreSQL cluster. Both require installed `frontend/` and `contracts/`
packages and Rust stable. It builds binaries and the production web, starts fresh API/web
listeners on 18187/4187, executes timetable then reader HTTP contracts, replaces
only its own random schema with an empty one, then runs the integrated Chromium
journey. `npm test -- --skip-build` requires already built binaries and frontend.

## Local model qualification

Start the reviewed, already installed model in a dedicated CPU-only runtime.
Record the model digest and license, runtime version, processor allocation,
OS memory cap and non-loopback egress restriction. Verify that only the local
model can run and unload it before beginning. Configure it to stay resident
during the replay. Use synthetic data throughout.

```sh
AI_LOCAL_PORT=11435 AI_LOCAL_MODEL=reviewed-model npm test --prefix tests -- --local-db --qualify-local-model
```

The runner starts an independent loopback API on port 18187 and seeds a
disposable schema. It checks refusal after consent, revision, destination or
rights changes. It measures the first request separately, then replays six
topics in both languages through the real API. Each successful request must
return supported citations within 20 seconds and leave reporting unchanged.
The run stops model dispatch at the first rejection or missed deadline and
verifies that removing the connector from the API environment leaves
deterministic analysis available. The JSON report records attempted sample
counts, statuses and nearest-rank p50 and p95 in milliseconds. One first
sample cannot characterize tail latency, and replay latency depends on the
runtime retaining its model between calls.

Measure peak resident memory for the isolated runtime, including its inference
children, with the host's process monitor. Record that measurement, CPU limit,
runtime egress evidence and the JSON report in the private qualification
record. Review semantic relevance with fictional material and rerun after
separate cold starts before approving a model. A structured pass measures
the application boundary. Model approval also needs those operator checks.
The rehearsal leaves the reader's existing preview configuration alone.

`node --test tests/local-model-qualification.test.mjs` validates the harness
with a loopback mock. It proves success and a foreign-citation failure without
providing evidence of actual inference performance.
Do not invoke Playwright directly against a shared API: its test commands mutate
the isolated fixtures and promote a synthetic administrator.

There is one ordered browser journey because the initial → duplicate → material
change scenario deliberately shares a single story and two isolated accounts.
It verifies real login, cookie flags, followed-topic ranking, search and topic
filters, saved/history state, exact rendered revision acknowledgement, duplicate
replay, returning-reader changes, citations, baseline/commuter/cyclist analysis,
consent and stale revisions, encrypted private profile persistence and user
switching, EN/pt-BR, 320px layout, axe, source administrator controls and denied
writes, and offline shell/API-cache isolation. Stable data attributes and semantic
controls identify elements; factual 08:15/08:35 values are intentional assertions.

The analysis portion also uses a loopback-only model mock and fictional note text
to exercise file limits, hidden metadata, keyboard selection, edits that invalidate
consent, unrelated links, an embedded instruction, timeout and isolation across
browser contexts. The mock accepts only the expected approved context.

The runner refuses occupied ports and never reuses or stops existing services.
Application logs, screenshots, videos and traces are disabled. Passwords and
profiles are synthetic; the server encryption key is random and memory-only.
The printed random schema name helps identify this runner's resources after a
forced termination. Normal success and failure paths stop only child processes
and drop only the runner's schema, never public or another suite's tables.

`npm run check:workflows` checks parsed YAML, triggers, permission, action pins and
the required Windows build. It complements actionlint; it does not execute
GitHub Actions. `npm run test:compose` checks an already healthy, dedicated
Compose project through its web listener on 4187 and needs no npm dependencies.

## Windows application

After building the [release executable](../desktop/README.md), run `npm test -- --desktop` in this directory on Windows. The extra stage launches that executable with a transient WebView2 data directory and a random loopback debugging port scoped to the test process. Run it on a trusted local machine with synthetic data only. It resets the disposable schema after the Chromium journey, seeds a fresh edition and creates a fixture reader. It verifies login, following, search, acknowledgement, saving, deterministic interpretation, settings, source link permissions, route query validation, logout and session separation, then removes the generated profile. It does not install the application. This optional stage needs a working desktop session and WebView2. The Windows CI job builds the package and runs native tests independently.

## Physical phones

The [mobile verification sessions](../docs/mobile-verification.md#phone-sessions) use the guided tour as a private reader. `phone-origin.mjs` is the HTTPS front for an iPhone on a network you control; it forwards one private address to the loopback reader and needs approval before use. Check it on loopback with `node --test tests/phone-origin.test.mjs` from the repository root.

## Guided timetable

Run `npm run tour -- --local-db` here to open a disposable Chromium window. Add `--pt-BR` for Portuguese or omit `--local-db` when a dedicated integration database is already configured. The fixture reader is created and signed in automatically. Press Enter in the terminal at each step. The tour drives only the local API and stops only the services it starts. Run `npm run test:tour -- --local-db` to verify the stages without an interactive window. The [timetable guide](../docs/timetable.md) describes the sequence.

A tour with `--skip-build` can read an existing production build while the preview is running on 4173. The separate read-only preview uses the Vite option that permits a second preview of the same files. It still refuses to reuse occupied test ports. Avoid concurrent builds or package installs.

## Disposable PostgreSQL

`--local-db` ignores any provided database URL. It requires a regular user and PostgreSQL 18 tools `initdb` and `pg_ctl` on PATH or in `PG_BIN`. Relative tool paths are resolved from the repository root. The helper also accepts the `PG_BIN` setting from the root `.env`. It generates a fresh password, uses SCRAM authentication and binds only to loopback port 55440. It never uses the application cluster or its passwords.

`npm run test:guard` verifies refusal of an occupied port and cleanup when PostgreSQL tools are missing. Run it separately from any temporary database test.

The runner shuts down its server and removes its own randomly named temporary directory on normal exit, including a failed assertion. An abrupt OS kill can interrupt this. Inspect the specific server data directory and confirm ownership before any manual cleanup. Never stop a database or remove directories by a shared prefix.

## Recovery rehearsal

Run `npm run test:recovery` from this directory after building the backend binaries. The [operator guide](../docs/recovery.md) covers PostgreSQL 18 clients, private ports, failure checks, the migration 1 snapshot and the independent follow-up run.
