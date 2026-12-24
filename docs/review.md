# Integration verification review

Scope: GitHub #7, baseline `b059d57`, branch `test/integration`. Changes are limited
to the independent `tests/` npm package, GitHub workflow, operations and this
review. No frontend, Rust, contract, migration or Docker changes are included.

## Verified locally on 2026-12-24

Windows, PostgreSQL 18 in the dedicated `integration` database, Rust stable and
Node 26.13.0/npm 11.20.0 were available. CI explicitly selects Node 24 LTS.
Database credentials were loaded privately into the environment and never logged
or committed. Test schemas had random names and excluded `public` from lookup.

| Command from repository root | Observed result |
| --- | --- |
| `cargo fmt --manifest-path backend/Cargo.toml --all -- --check` | Passed |
| `cargo clippy --locked --manifest-path backend/Cargo.toml --all-targets -- -D warnings` | Passed |
| `cargo test --locked --manifest-path backend/Cargo.toml` | 20 passed, none skipped (15 library, 1 accounts, 3 ingestion, 1 timetable) |
| `cargo build --locked --manifest-path backend/Cargo.toml --bins` | Passed |
| `npm.cmd test --prefix contracts` | 3 schema/contract tests passed |
| `npm.cmd run check:api --prefix frontend` | No generated API drift |
| `npm.cmd run lint --prefix frontend` | Passed |
| `npm.cmd run format:check --prefix frontend` | Passed |
| `npm.cmd test --prefix frontend` | 19 passed |
| `npm.cmd run build --prefix frontend` | TypeScript and production build passed |
| `npm.cmd run test:browser --prefix frontend` | 10 mocked production Chromium tests passed |
| `node tests/run.mjs --skip-build` | Both real HTTP regressions, then 1 independent integrated Chromium journey passed |
| `node tests/run.mjs` | Full build and same real HTTP/Chromium sequence passed; owned resources cleaned up |
| `npm.cmd run check:workflows --prefix tests` | YAML, event, permission, runner, action SHA and desktop gate checks passed |
| `npm.cmd audit --prefix tests` | Zero known dependency vulnerabilities |

The independent browser journey proves real registration/login/logout and cookie
protection, persisted follows and ranking, filtered search, bookmarks/history,
exact revision reads, initial/duplicate/change replay, citations and unchanged
reporting across optional commuter/cyclist interpretation. It verifies private
profile persistence, user switching with isolated preferences and server state,
no private browser storage, denied missing-header/guest/non-admin/stale/consent
requests, administrator pause/re-enable, and denied pending-source enablement.
It also verifies EN/pt-BR reporting, 320px layout without horizontal overflow,
zero axe violations on the real story in both languages, offline shell fallback
and absence of cached API responses. The fixture worker runs twice and preserves
the same story summaries. All stories are synthetic and external AI/live sources
are disabled. The browser rejects off-origin traffic; none was attempted.

Test authoring exposed a navigation race in the harness after logout and a
timeline comparison made before opening a citation. Both harness assertions were
corrected; no product defect was established. The initial failed harness had a
Windows child-exit cleanup hang; the runner now recognizes terminated children.
Its one leftover synthetic schema was identified and removed explicitly after
verifying its contents. Subsequent runs cleaned up normally.

## Workflow review and residual risks

Checkout v6.0.2 (`de0fac2e4500dabe0009e67214ff5f5447ce83dd`) and setup-node v6.1.0
(`395ad3262231945c25e8478fd5baf05154b1d79f`) were verified against their upstream
release tags using `git ls-remote`. The workflow uses full SHAs and disables
persisted checkout credentials. No artifacts, raw service logs, resolved Compose
configuration or generated secrets are uploaded.

`tests/.cache/actionlint/actionlint.exe -shellcheck= -pyflakes=
.github/workflows/verify.yml` passed with actionlint 1.7.12. Its downloaded release
archive was checked against the upstream SHA-256 checksum before execution. The
binary and archive are ignored local tooling. ShellCheck and Python checks were
disabled because neither tool is installed here; no Python steps exist.

Docker Engine is unavailable on this machine. Compose configuration, build,
health and web-proxy smoke are automated for Linux CI but have **not** been run
here. Dockerfiles and `.dockerignore` were reviewed: backend production builds
use `cargo build --release --bins`, embedded migrations are production sources,
and the frontend production command uses the OpenAPI contract and source tree;
neither requires ignored tests. Runtime container networking, image availability
and health timing remain CI risks until the coordinator triggers that job.

The Windows Tauri gate and commands were agreed with the coordinator. The
baseline has no desktop manifest; native compilation and NSIS output remain
unverified until desktop integration. No installer is published or uploaded.
GitHub Actions execution, Node 24 behavior, Linux browser system dependencies and
Compose runtime are not proven by local Windows checks or static YAML review.

The suite intentionally uses the deterministic provider, synthetic reporting and
local HTTP. It does not validate live feeds, external AI, TLS termination, real
credentials, public deployment, cross-machine load or manual screen-reader use.
Axe is an automated check, not a complete accessibility review. Forced process
termination may leave the printed owned schema behind; normal assertion failures
run cleanup. No shared tables are reset.
