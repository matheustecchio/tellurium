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

The worker is an independent Tokio process. Both processes migrate on startup using the existing database entry point. No browser, API process, model provider or orchestration service is required. `INGESTION_MODE` defaults to `fixtures`. The default cycle interval is 900 seconds; `WORKER_INTERVAL_SECONDS` accepts 60–86400 seconds. Fixture attempts honor that interval, including 60 seconds; official sources keep a minimum 900-second attempt interval. `--once` runs one cycle and exits, including normal permission, cooldown and lock checks. It does not override rate limits. Ctrl-C interrupts the scheduler sleep cleanly. Source failures are recorded and retried; database/configuration/heartbeat failures exit with a static diagnostic and nonzero status.

Set optional `WORKER_HEARTBEAT_PATH` to an operator-owned small local file outside the repository. Startup and every completed cycle write an opaque UTC Unix timestamp. Health checks should compare freshness to the configured interval plus cycle duration and operational tolerance. With two live sources, transport timeout contributes at most 50 seconds per cycle, excluding database waits. This file contains no credentials or source content. An unwritable configured path fails startup/cycle completion.

## Reviewed live adapters

Live ingestion requires **both** `INGESTION_MODE=live` with `ALLOW_LIVE_SOURCES=true` and a separately enabled, approved official registry row with dated license review plus storage and display permission. Invalid modes fail closed. There is no live fallback from fixtures, no discovery intake, no arbitrary URL configuration and no linked-page retrieval. Source enablement and API authorization remain core-owned; the worker never enables sources. AI permission remains separate: USGS and ECB evidence is not authorized for model use.

Fixed endpoints:

- USGS: `https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/all_day.geojson`. Only `net=us` earthquake features are accepted. Other networks are ignored. Retained fields are event identity, numeric magnitude/location/depth, review status, event/update times and the exact USGS event URL. Narratives, place labels, products and partner contributions are ignored. Generated English/pt-BR text distinguishes reviewed observations, preliminary uncertainty and unknown impacts. This is not an emergency alert service.
- ECB: `https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml`. Only the daily dated USD reference value is retained. The decimal string is preserved exactly, including trailing zeros. No rounding, conversion, forecast or named-author material is stored. The synthesis includes attribution, free availability, information-only purpose and the official reference page. ECB supplies a source date, so midnight UTC represents that date, not an asserted intraday publication time. Changes within the same source date have no reliable ordering and do not replace the first observation solely because they arrived later.

Transport uses HTTPS with platform certificate validation, no environment proxy, no redirects, 5-second connect and 20-second request limits, an overall 25-second adapter limit, expected media types and a streamed 2 MiB maximum body. Both parsers independently enforce the size limit and validate structured fields. XML DTDs/entities, missing or duplicate USD values, malformed dates, out-of-range numbers and unsafe event links are rejected. Raw response bodies are never stored or logged. Evidence IDs derive from source identity and update time (USGS), or date and exact value (ECB).

## Ordering, transactions and health

`ingest_reports(pool, reports, live)` is an ingestion-owned normalized batch interface, not a DTO or HTTP endpoint. `live` is an explicit capability supplied by validated worker configuration, never by feed input. The original CLI wraps its bulletin into a normalized report and calls the same transactional application function as the worker. All persistence uses bound SQL parameters.

A transaction-scoped PostgreSQL advisory lock (24001) serializes creation, evidence and revisions with CLI ingestion. A concurrent worker that cannot acquire the lock skips its cycle; no duplicate source attempt is started. This deliberately favors simple correctness over ingestion throughput and can briefly block manual ingestion during a live fetch. Registry rows are locked through the transaction to prevent a permission-change race. A worker cycle gathers all eligible sources and orders their normalized reports by publication time and stable evidence ID, across publisher boundaries. Manual batches use the same ordering.

A new evidence item may corroborate a story without changing its revision. Materiality compares factual value, certainty status and event time against the current story. The publication watermark includes every existing evidence item, including nonmaterial corroboration, so a late conflicting older report cannot reverse a newer observation. Equal-time conflicting reports remain evidence but do not manufacture a later development; deterministic evidence-ID order resolves clean-batch ordering. Evidence-ID collisions with another story or source reject the report before creating a story. Replays preserve evidence, revisions and reader cursors.

Every eligible worker source attempt has `ingestion_runs` history and `sources` health. Each report uses a savepoint. A rejected report leaves no partial writes and marks its source failed. Later reports for that same story from this source wait for the next cycle to preserve revision order. Other stories from the same feed and reports from independent sources can still commit. The failed run records how many new evidence items it did accept. Fetch/schema failures accept none. `last_error` and run `error_code` contain static reasons only. Success clears failure state, updates `last_success_at` and schedules the next attempt. Failure preserves the previous success and doubles the source interval on each repeated failure, capped at 86400 seconds (900/1800/3600 seconds by default; 60/120/240 for 60-second fixtures). Permissions, cooldown and lock skips do not count as attempts.

`sources.items_processed` is cumulative **new evidence accepted by worker attempts**. `ingestion_runs.items_processed` is that run's new evidence count, including nonmaterial corroboration and excluding replay. Manual CLI calls do not fabricate worker health/history. Health and history commit atomically with accepted reports; a terminated process or lost database connection rolls back its in-flight cycle, so there is no durable history row for that interrupted attempt. The heartbeat then becomes stale. No raw feeds, account context or reader state are changed by ingestion.

## Fixture corpus and verification

The corpus contains six original explicitly synthetic stories: Route 24 (transport), tidal garden (climate), night observatory (science), repair market (economy), river archive (culture) and library mesh (technology). Every story has English and Brazilian Portuguese title, summary and context, with localized timeline fields and local evidence citations. The civic desk supplies multiple genuine developments within each of five stories, including open questions and disputed claims; the bulletin supplies later corroboration. Confirming a plan or test result does not imply that an unresolved scientific, economic or historical claim became true. Source publication and event dates remain distinct.

The [wire bulletins](fixtures/follow-ups.json) exercise classification by type and matching by normalized district and subject. Two reports with different titles confirm the same Northbank signal. Only the first new state advances the timeline. These controlled rules are deliberately limited to supported sources.

The small official-shaped samples in `fixtures/` are synthetic test data, not downloaded feeds. Official adapter tests run without external HTTP calls. With the dedicated local PostgreSQL database configured and `CARGO_BUILD_JOBS=2`, run:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build
cargo build --release
```

`tests/ingestion.rs` uses isolated PostgreSQL schemas. It runs the CLI sequence, two concurrent `worker --once` processes, replay, heartbeat, publication-watermark regression, source permission rejection, evidence collisions, certainty changes and injected database failure and recovery. Parser tests check partner filtering, exact ECB decimal precision, URL and body bounds, malformed XML and DTD rejection. The workflow retains no downloaded article text. The [timetable guide](../docs/timetable.md) exercises the signed-in flow using the optional `FIXTURE_READER_ID` in the test CLI. No HTTP endpoint can backdate a visit.

See [integrated verification](../docs/review.md) for local and CI checks. The limits on interrupted cycles and larger event corpora are tracked under [#21](https://github.com/matheustecchio/tellurium/issues/21) and [#20](https://github.com/matheustecchio/tellurium/issues/20).
