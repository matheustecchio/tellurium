# Timetable acceptance case

All names and evidence are fictional. All timestamps below use UTC on 2026-03-16. The journey is the 2026-03-17 morning Route 24 service from Harbour Square to Northbank. Its stable story id is `route-24`, topic `transport`. A time alone represents the local departure in this fictional timetable.

1. In a fresh database ingest `initial`. Harbour Transit publishes at 06:30. The current departure is 08:15. A first visit has revision 1 and zero unread developments. Record revision 1 read at 07:00 through the test harness.
2. Ingest `duplicate`. The Northbank Bulletin confirms the same departure at 18:30. At 19:00 there are two sources, one story, one timeline entry and zero unread developments. Replaying a fixture does nothing.
3. Ingest `change`. A 19:05 Harbour Transit bulletin moves the departure to 08:35. The saved reader sees exactly one update with 08:15, 08:35 and the new citation. A second acknowledgement hides the unread marker but leaves the timeline intact.
4. Compare a sample commuter who needs to arrive by 09:00 with someone who cycles. Make their context editable, optional and clearly scoped. Only the interpretation changes. Never invent arrival times. No model calls, raw scraped content or network access are necessary.

For the first slice, the backend provides `cargo run --bin fixture -- initial|read-0700|duplicate|change` as four separate commands, a real `api` binary on 127.0.0.1:8080, automatic migrations and an explicit DATABASE_URL. The clock-controlled read is test-only. Never expose a public route to advance the fixture or backdate a visit.

## Milestone 1 evidence

The browser captured these screens from a production Vite build connected to Axum and PostgreSQL. At 19:00 the second publisher appears in the source list and the timeline still has one revision. After the 19:05 correction, the reader sees the previous and current departure, plus the bulletin. The web client retains the snapshot it opened even after the read acknowledgement succeeds.

| Before the correction | After the correction |
| --- | --- |
| ![No material change with two sources](proof/timetable-duplicate.png) | ![Updated time with Harbour Transit citation](proof/timetable-change.png) |

The [contract regression](../contracts/README.md) checks HTTP responses and the [browser tests](../frontend/README.md) cover interaction. Evidence is synthetic. Screens here document the initial vertical slice as a historical comparison.
