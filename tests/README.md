# Independent integrated verification

This separate npm package exercises the real PostgreSQL database, API binaries,
fixture ingestion worker and production frontend. It imports no frontend fixtures
or mock server. The browser guard rejects off-origin requests; same-origin requests
continue to the real services. Only synthetic reporting and deterministic analysis
are used. No upstream API or paid provider is contacted.

Follow [operations](../docs/operations.md) for setup and commands and
[review](../docs/review.md) for the observed results and unverified environments.
Run `npm ci` in this directory and install Chromium with
`npx playwright install chromium` (`--with-deps` on Linux). Node 24 LTS is the CI
runtime. The committed lockfile belongs to this package, independently of frontend.

`npm test` requires `DATABASE_URL` pointing to the dedicated `integration` database
with schema creation rights, plus installed `frontend/` and `contracts/` packages
and Rust stable. It builds binaries and the production web, starts fresh API/web
listeners on 18187/4187, executes timetable then reader HTTP contracts, replaces
only its own random schema with an empty one, then runs the integrated Chromium
journey. `npm test -- --skip-build` requires already built binaries and frontend.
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

After building the [release executable](../desktop/README.md), run `npm test -- --desktop` in this directory on Windows. The extra stage launches that executable with a transient WebView2 data directory and a random loopback debugging port scoped to the test process. Run it on a trusted local machine with synthetic data only. It creates a new fixture reader in the same disposable integration schema, verifies login, following, search, acknowledgement, saving, deterministic interpretation, settings, logout and session separation, then removes the generated profile. It does not install the application. This optional stage needs a working desktop session and WebView2. The Windows CI job builds the package and runs native tests independently.

## Guided timetable

With the same local `integration` database and dependencies, run `npm run tour` here to open a disposable Chromium window. The fixture reader is created and signed in automatically. Press Enter in the terminal at each step. The tour drives only the local API and stops only the services it starts. Run `npm run test:tour` to verify the stages without an interactive window. The [timetable guide](../docs/timetable.md) describes the sequence.
