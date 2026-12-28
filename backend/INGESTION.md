# Ingestion and independent worker

The ingestion module owns normalization, permission enforcement, fixture reporting and worker scheduling. Public `seed::Bulletin`, `seed::bulletin(case)` and `ingestion::ingest(pool, bulletin)` signatures remain compatible. The fixture binary accepts exactly `initial`, `read-0700`, `duplicate` or `change` and keeps its original success output. The original Route 24 IDs and 08:15 → 08:35 values remain stable. Timeline timestamps describe the March 16 announcement; `stories.event_at` describes the March 17 scheduled departure.

## Running

Configure `DATABASE_URL` through the local secret manager; never print or commit it. From `backend/`:

```powershell
cargo run --bin fixture -- initial
cargo run --bin fixture -- read-0700
cargo run --bin fixture -- duplicate
cargo run --bin fixture -- change
cargo run --bin worker -- --once
cargo run --bin worker
```

The worker is an independent Tokio process. Both processes migrate on startup using the existing database entry point. No browser, API process, model provider or orchestration service is required. `INGESTION_MODE` defaults to `fixtures`. The scheduler checks due sources every 15 seconds. The default source interval is 900 seconds. `WORKER_INTERVAL_SECONDS` accepts 60–86400 seconds. Fixture attempts honor that interval, including 60 seconds; official sources keep a minimum 900-second attempt interval. `--once` runs one cycle and exits, including normal permission, cooldown and lock checks. It does not override rate limits. Ctrl-C stops the scheduler, including during an active cycle. A canceled active attempt follows the same lease recovery path as a crash. Source failures are recorded and retried; database/configuration/heartbeat failures exit with a static diagnostic and nonzero status.

Set optional `WORKER_HEARTBEAT_PATH` to an operator-owned small local file outside the repository. Startup and every completed cycle write an opaque UTC Unix timestamp. Health checks should compare freshness to the configured interval plus cycle duration and operational tolerance. With two live sources, transport timeout contributes at most 50 seconds per cycle, excluding database waits. This file contains no credentials or source content. An unwritable configured path fails startup/cycle completion.

## Reviewed live adapters

Live ingestion requires **both** `INGESTION_MODE=live` with `ALLOW_LIVE_SOURCES=true` and a separately enabled, approved official registry row with dated license review plus storage and display permission. Invalid modes fail closed. There is no live fallback from fixtures, no discovery intake, no arbitrary URL configuration and no linked-page retrieval. Source enablement and API authorization remain core-owned; the worker never enables sources. AI permission remains separate: USGS and ECB evidence is not authorized for model use.

Fixed endpoints:

- USGS: `https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/all_day.geojson`. Only `net=us` earthquake features are accepted. Other networks are ignored. Retained fields are event identity, numeric magnitude/location/depth, review status, event/update times and the exact USGS event URL. Narratives, place labels, products and partner contributions are ignored. Generated English/pt-BR text distinguishes reviewed observations, preliminary uncertainty and unknown impacts. A reviewed timestamp is labelled as a correction only when it changes the established event time. Migration `0012` repairs earlier evidence labels without changing story revisions. This is not an emergency alert service.
- ECB: `https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml`. Only the daily dated USD reference value is retained. The decimal string is preserved exactly, including trailing zeros. No rounding, conversion, forecast or named-author material is stored. The synthesis includes attribution, free availability, information-only purpose and the official reference page. ECB supplies a source date, so midnight UTC represents that date, not an asserted intraday publication time. Changes within the same source date have no reliable ordering and do not replace the first observation solely because they arrived later.

Transport uses HTTPS with platform certificate validation, no environment proxy, no redirects, 5-second connect and 20-second request limits, an overall 25-second adapter limit, expected media types and a streamed 2 MiB maximum body. Both parsers independently enforce the size limit and validate structured fields. XML DTDs/entities, missing or duplicate USD values, malformed dates, out-of-range numbers and unsafe event links are rejected. Raw response bodies are never stored or logged. Evidence IDs derive from source identity and update time (USGS), or date and exact value (ECB).

## Ordering, transactions and health

`ingest_reports(pool, reports, live)` is an ingestion-owned normalized batch interface, not a DTO or HTTP endpoint. `live` is an explicit capability supplied by validated worker configuration, never by feed input. The original CLI wraps its bulletin into a normalized report and calls the same transactional application function as the worker. All persistence uses bound SQL parameters.

A short transaction locks the source row, reconciles any expired claim and checks the current policy and cooldown. An eligible source receives a committed attempt ID, a 90-second lease and a rate floor before it can dispatch. At most one attempt per source can be running. Other workers encountering an active lease defer until a later pass. A second worker may process other due sources concurrently. The statically configured official adapters fetch independently with the existing 25-second overall limit.

A bounded apply transaction uses advisory lock 24001 to serialize material evidence, revisions and rights decisions. It locks the claimed source and attempt, checks the lease against PostgreSQL time, and validates the policy epoch. A stale ID cannot finish another owner's attempt. A pause followed by rapid re-enablement still invalidates the response. A policy change during transport results in a skipped attempt and no accepted observations. If the write phase fails or exceeds 30 seconds, the transaction rolls back and the committed attempt remains available for expiry recovery.

For current official adapters, event identities belong to separate sources and each response is ordered by publication time and stable evidence ID. The deterministic local fixture edition deliberately claims and orders eligible batches together because its reporters share historical event identities. Manual CLI batches retain the same ordering and publication watermark. A future adapter that shares identities across live publishers needs separate ordering review.

A new evidence item may corroborate a story without changing its revision. Materiality compares factual value, certainty status and event time against the current story. The publication watermark includes every existing evidence item, including nonmaterial corroboration, so a late conflicting older report cannot reverse a newer observation. Equal-time conflicting reports remain evidence but do not manufacture a later development; deterministic evidence-ID order resolves clean-batch ordering. Evidence-ID collisions with another story or source reject the report before creating a story. Replays preserve evidence, revisions and reader cursors.

Every eligible worker source attempt has `ingestion_runs` history and `sources` health. Each report uses a savepoint. A rejected report leaves no partial writes and marks its source failed. Later reports for that same story from this source wait for the next cycle to preserve revision order. Other stories from the same feed and reports from independent sources can still commit. The failed run records how many new evidence items it did accept. Fetch/schema failures accept none. `last_error` and run `error_code` contain static reasons only. Success clears failure state, updates `last_success_at` and schedules the next attempt. Failure preserves the previous success and doubles the source interval on each repeated failure, capped at 86400 seconds (900/1800/3600 seconds by default; 60/120/240 for 60-second fixtures). Permissions, cooldown and lock skips do not count as attempts.

`sources.items_processed` is cumulative **new evidence accepted by worker attempts**. `ingestion_runs.items_processed` is that run's new evidence count, including nonmaterial corroboration and excluding replay. Manual CLI calls do not fabricate worker health/history. Health and attempt completion commit atomically with any accepted evidence. A lost process leaves a running attempt. At expiry, the sources API exposes a safe interruption message even before a reaper runs. On a subsequent pass for that adapter, a worker marks the attempt interrupted and preserves the previous last-success time. The next eligible time is the later of the already recorded rate floor and the original start plus the applicable retry delay. A later pass may issue a new attempt ID. Disabled sources are reconciled on the same pass, but cannot fetch. A mode change may leave an expired attempt visible until a worker in the original mode reconciles it.

### Reading health

- Heartbeat mtime or the Unix timestamp reports a worker loop reaching a scheduler checkpoint. It can remain fresh when every upstream source is paused, cooling down or failing.
- Source freshness is time since `sources.last_success_at`. An untouched or disabled source may have no success date. Interpret the age alongside its permissions and `next_attempt_at`.
- Claim contention is a due worker yielding to the existing lease for that source. It creates no duplicate attempt. Inspect the active lease deadline and mode when several workers run.
- Expired running attempts are eligible for recovery. Interrupted attempts have been reconciled. The partial result count is distinct from the number of source publications. Safe error categories include transport failure, HTTP error, timeout, invalid data, pipeline rejection, rights changes and interruption. Raw errors, URLs, credentials and response bodies are omitted.

The following operator query exposes only aggregate counts, grouped by source:

```sql
SELECT source_id,
       count(*) FILTER (WHERE status='running' AND lease_expires_at>clock_timestamp()) AS active,
       count(*) FILTER (WHERE status='running' AND lease_expires_at<=clock_timestamp()) AS expired,
       count(*) FILTER (WHERE status='interrupted') AS interrupted,
       count(*) FILTER (WHERE status='skipped' AND error_code='policy_changed') AS policy_skips
FROM ingestion_runs GROUP BY source_id ORDER BY source_id;
```

No raw feeds, account context or reader state are changed by ingestion.

## Reviewed editorial briefs

The local editorial pilot accepts original bilingual factual summaries of
individually reviewed Agência Brasil and Agência Câmara coverage. The
[source review](../docs/sources.md#editorial-source-review) records the permitted
scope. Check the original article and credit its author. Do not include
publisher prose, partner reporting, images or embedded assets. Each source
starts disabled and must pass the same registry checks as the worker.

Pass one reviewed JSON array to `editorial_import` with `DATABASE_URL` and
`ALLOW_LIVE_SOURCES=true` set for the intended private database. The importer
validates the original host and article path, keeps stable evidence identities,
and does not contact the publisher or a model. Reuse an existing story identifier
for coverage of the same event. Keep the bilingual development values identical
for corroboration and change them only for a material development.

```json
[{
  "source": "agencia-brasil",
  "story": "reviewed-fictional-conservation",
  "topic": "science",
  "title": ["Park starts a conservation project", "Parque inicia projeto de conservação"],
  "summary": ["The fictional project began in the reserve.", "O projeto fictício começou na reserva."],
  "context": ["Synthetic article review.", "Revisão de reportagem fictícia."],
  "development": ["Project started", "Projeto iniciado"],
  "byline": "Synthetic Desk",
  "url": "https://agenciabrasil.ebc.com.br/meio-ambiente/noticia/2026-03/fictional-conservation",
  "status": "confirmed",
  "published": "2026-03-19T00:00:00Z",
  "publication_date_only": true
}]
```

In this synthetic example the publication time is unknown. A date-only brief
uses midnight UTC as a storage convention without displaying an hour. Review
each brief's uncertainty and distinguish planned developments from completed ones.
The home feed ranks reviewed newsroom coverage from the past seven days ahead
of technical records after the reader's topic and unread priorities.
Latest stays chronological. This
curated path is independent of scheduled data collection.

## Fixture corpus and verification

The corpus contains six original explicitly synthetic stories: Route 24 (transport), tidal garden (climate), night observatory (science), repair market (economy), river archive (culture) and library mesh (technology). Every story has English and Brazilian Portuguese title, summary and context, with localized timeline fields and local evidence citations. The civic desk supplies multiple genuine developments within each of five stories, including open questions and disputed claims; the bulletin supplies later corroboration. Confirming a plan or test result does not imply that an unresolved scientific, economic or historical claim became true. Source publication and event dates remain distinct.

The [wire bulletins](fixtures/follow-ups.json) exercise classification by type and matching by normalized district and subject. Two reports with different titles confirm the same Northbank signal. Only the first new state advances the timeline. These controlled rules are deliberately limited to supported sources.

The [offline event evaluation](../docs/event-matching.md) compares these
identity rules with time-bounded bilingual candidates and a local review journal.

The reviewed adapters also classify reported event times. Keep source
publication dates and per-evidence clock values separate. A later estimated
or undated observation can add evidence while the story keeps its canonical
clock. An explicit correction can produce a cited clock revision. See
[the temporal evidence decision](../docs/adr/0006-temporal-evidence.md).

The small official-shaped samples in `fixtures/` are synthetic test data, not downloaded feeds. Official adapter tests run without external HTTP calls. With the dedicated local PostgreSQL database configured and `CARGO_BUILD_JOBS=2`, run:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build
cargo build --release
```

`tests/ingestion.rs` uses isolated PostgreSQL schemas. It runs the CLI sequence, two concurrent `worker --once` processes, replay, heartbeat, publication-watermark regression, source permission rejection, evidence collisions, certainty changes and injected database failure and recovery. Parser tests check partner filtering, exact ECB decimal precision, URL and body bounds, malformed XML and DTD rejection. The workflow retains no downloaded article text. The [timetable guide](../docs/timetable.md) exercises the signed-in flow using the optional `FIXTURE_READER_ID` in the test CLI. No HTTP endpoint can backdate a visit.

See [integrated verification](../docs/review.md) for local and CI checks. The lease regression uses two subprocesses, a delayed loopback HTTP fixture and database timestamps to simulate expiry. It verifies sibling progress, interruption recovery, rate floors, policy changes, fencing and an unchanged reader cursor. No production transport override is installed. Broader event matching is tracked in [#20](https://github.com/matheustecchio/tellurium/issues/20).
