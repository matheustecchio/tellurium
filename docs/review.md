# Tellurium 0.1.0 verification

The final integration review is [PR #25](https://github.com/matheustecchio/tellurium/pull/25). This record covers private development and local evaluation. See [operations](operations.md) for prerequisite packages, ports and the dedicated PostgreSQL database. The automated checks use synthetic reports and deterministic analysis.

## Local results on 2026-12-24

The integrated checkout was exercised on Windows with PostgreSQL 18, Rust stable, Node 26 and Chromium. Tests used dedicated databases or randomly named temporary schemas. The table lists commands from the repository root unless a directory is specified.

| Check | Result |
| --- | --- |
| In `backend/`, run `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` and debug and release builds | Passed. 22 tests covered the library, accounts, ingestion and timetable, including a database upgrade. |
| `npm test --prefix contracts` and `npm run check:api --prefix frontend` | Three schema checks passed and generated client types matched OpenAPI. |
| In `frontend/`, run `npm run lint`, `npm run format:check`, `npm test`, `npm run build` and `npm run test:browser` | Passed. 26 Vitest tests and 14 production Chromium cases with intercepted requests. |
| `npm test --prefix tests` | Passed both real HTTP regressions and an independent integrated Chromium journey with Axum, the fixture worker and PostgreSQL. |
| `npm run test:tour --prefix tests` | Passed the automated counterpart of the [guided timetable walkthrough](timetable.md#try-it-in-a-browser) in English and Brazilian Portuguese. The Portuguese run used the optional temporary cluster and left the main preview available. |
| [Windows build](../desktop/README.md) | Formatting and warning-denied Clippy passed, seven native tests passed and the locked release executable and NSIS package were built. |
| In `tests/`, run `npm test -- --desktop` after rebuilding the release executable | Passed the real Windows WebView2 journey, including an independently authenticated client observing saved state. |
| `npm run check:workflows --prefix tests`, actionlint and `docker compose config --quiet` | Passed. Docker Engine execution took place in Linux CI. |

The initial [hosted workflow](https://github.com/matheustecchio/tellurium/actions/runs/51533026467) passed all three jobs on Node 24. See [main runs](https://github.com/matheustecchio/tellurium/actions/workflows/verify.yml?query=branch%3Amain) for post-merge verification. Consult [the current PR checks](https://github.com/matheustecchio/tellurium/pull/25/checks) for the latest revision, including the upgrade, tour and Compose restart regressions. Hosted checks have read-only repository access. They do not upload packages, logs containing credentials or browser traces.

## What was observed

- **Updates.** A reader acknowledged the 08:15 departure at 07:00. By 19:00 two publishers agreed about it, with no change. The 19:05 correction created one 08:15 → 08:35 update with a source. Reopening cleared the unread indicator and retained the timeline. An existing first-milestone database retained the read and both original citations through the upgrade.
- **Personalization.** Following changed the front page. Saving, searching, history and the changes filter worked across sessions. A commuter and a cyclist saw different interpretations of identical reporting. Arrival remained unknown. The tests rejected stale revisions and missing consent. In the browser and the packaged application, submission clears the draft and consumes the opt-in for that request.
- **Independence.** A separate worker ran two 60-second fixture cycles without a browser or API. The second cycle added three successful source attempts while retaining six stories and 28 distinct pieces of evidence. The normal interval is 900 seconds.
- **Privacy.** Separate readers had separate preferences, cursors, bookmarks, sessions and encrypted settings. Tests covered cross-tab identity changes, credential replacement and removal, failure redaction, policy withdrawal, denied source administration and the external request budget. A local compatible mock exercised transport and generated-response validation without a paid request.
- **Browser.** Chromium reported no installability errors for the production shell. Browser tests checked English and Brazilian Portuguese, 320 px layout, keyboard access, offline fallback and absence of cached API responses. Pagination tests covered an exact last page and removal of the final results. Automated axe checks found no violations on the tested story views.
- **Desktop.** The [packaged reader](proof/desktop.png) logged in, followed, searched, acknowledged, saved, requested a deterministic interpretation, changed language and theme, and signed out. The session stayed in Rust memory. The web session was independent. The native bridge rejected unsupported queries and the registry showed pending source addresses as text.
- **Optional official inputs.** A separate one-off check in an isolated database obtained 18 qualifying USGS observations and one ECB observation. Both remained ineligible for AI processing and were disabled again. Counts vary with publication time. Live sources are never required for the tests or the default edition. See [permissions and attribution](sources.md).

## Limits and follow-up

Browser installability checks do not cover every physical device or a complete assistive technology review. The NSIS package has no distribution certificate and was neither installed nor published. The compatible provider was exercised against a local mock. A valid citation identifier does not establish semantic accuracy of generated text. No external model request, public deployment or load certification was performed.

See [the roadmap](https://github.com/matheustecchio/tellurium/issues/10) for release gates, future work and acceptance criteria. The [delivery sequence](integration.md#review-order) records the dependencies between reviews.

For keyboard, reflow and assistive-technology status, see
[assistive reading verification](assistive-reading.md).
