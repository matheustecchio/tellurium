# Timetable acceptance case

All names and evidence are fictional. All timestamps below use UTC on 2026-03-16. The journey is the 2026-03-17 morning Route 24 service from Harbour Square to Northbank. Its stable story id is `route-24`, topic `transport`. A time alone represents the local departure in this fictional timetable.

1. In a fresh database ingest `initial`. Harbour Transit publishes at 06:30. The current departure is 08:15. A first visit has revision 1 and zero unread developments. Record revision 1 read at 07:00 through the test harness.
2. Ingest `duplicate`. The Northbank Bulletin confirms the same departure at 18:30. At 19:00 there are two sources, one story, one timeline entry and zero unread developments. Replaying a fixture does nothing.
3. Ingest `change`. A 19:05 Harbour Transit bulletin moves the departure to 08:35. The saved reader sees exactly one update with 08:15, 08:35 and the new citation. A second acknowledgement hides the unread marker but leaves the timeline intact.
4. Compare a sample commuter who needs to arrive by 09:00 with someone who cycles. Make their context editable, optional and clearly scoped. Only the interpretation changes. Never invent arrival times. No model calls, raw scraped content or network access are necessary.

## Try it in a browser

Use the [native prerequisites and browser installation](../README.md#walk-through-the-changing-story). From the repository root run `npm run tour --prefix tests -- --local-db` (use `npm.cmd` in Windows PowerShell). The runner starts its own temporary PostgreSQL cluster on 127.0.0.1:55440, builds the application, launches Chromium and signs in with a generated fictional account. Press Enter in the terminal after each step.

- For the Portuguese guide and reader, add `--pt-BR`.
- With the current native preview already built and running, use `npm run tour --prefix tests -- --local-db --pt-BR --skip-build`. This opens a separate preview at 4187 and API at 18187 using the same read-only static files. Leave the installer, bundler and development build stopped during that tour.
- To use an existing [dedicated verification database](operations.md#native-integrated-checks) instead, set `DATABASE_URL` privately and omit `--local-db`. The database name must be `integration`.

| Stop | What to look for |
| --- | --- |
| History | The client has a 07:00 read of the original 08:15 departure. |
| What changed at 19:00 | The second publisher added evidence. The list is empty. |
| What changed at 19:05 | One story appears. Let the tour open it to keep the change snapshot. |
| Story | Compare 08:15 and 08:35, inspect the source and try the editable commuter and cycling profiles. Explicit consent is required each time. |
| Front page | The worker populates the rest of the six-topic edition. Revisit the story to check that its history remains. |

The final Enter closes the browser and removes the dedicated schema. The automated equivalent is `npm run test:tour --prefix tests -- --local-db`. These tools create no permanent demo credentials. Use only invented context. The normal worker seeds the completed edition on its first scheduled cycle.

## CLI and HTTP checks

The backend provides `cargo run --bin fixture -- initial|read-0700|duplicate|change` as four separate commands, a real `api` binary on 127.0.0.1:8080, automatic migrations and an explicit DATABASE_URL. The clock-controlled read is test-only. Never expose a public route to advance the fixture or backdate a visit.

## Milestone 1 evidence

The browser captured these screens from a production Vite build connected to Axum and PostgreSQL. At 19:00 the second publisher appears in the source list and the timeline still has one revision. After the 19:05 correction, the reader sees the previous and current departure, plus the bulletin. The web client retains the snapshot it opened even after the read acknowledgement succeeds.

| Before the correction | After the correction |
| --- | --- |
| ![No material change with two sources](proof/timetable-duplicate.png) | ![Updated time with Harbour Transit citation](proof/timetable-change.png) |

The [contract regression](../contracts/README.md) checks HTTP responses and the [browser tests](../frontend/README.md) cover interaction. Evidence is synthetic. Screens here document the initial vertical slice as a historical comparison.
