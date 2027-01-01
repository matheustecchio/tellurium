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

Set optional `WORKER_HEARTBEAT_PATH` to an operator-owned small local file outside the repository. Startup and every completed cycle write an opaque UTC Unix timestamp. Health checks should compare freshness to the configured interval plus cycle duration and operational tolerance. Live adapters fetch concurrently with an individual 25-second deadline. This file contains no credentials or source content. An unwritable configured path fails startup/cycle completion.

## Reviewed live adapters

Live ingestion requires **both** `INGESTION_MODE=live` with `ALLOW_LIVE_SOURCES=true` and a separately enabled, approved official registry row with dated license review plus storage and display permission. Invalid modes fail closed. There is no live fallback from fixtures, no discovery intake, no arbitrary URL configuration and no linked-page retrieval. Source enablement and API authorization remain core-owned; the worker never enables sources. AI permission remains separate: USGS and ECB evidence is not authorized for model use.

Fixed endpoints:

- USGS: `https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/all_day.geojson`. Only `net=us` earthquake features are accepted. Other networks are ignored. Retained fields are event identity, numeric magnitude/location/depth, review status, event/update times and the exact USGS event URL. Narratives, place labels, products and partner contributions are ignored. Generated English/pt-BR text distinguishes reviewed observations, preliminary uncertainty and unknown impacts. A reviewed timestamp is labelled as a correction only when it changes the established event time. Migration `0012` repairs earlier evidence labels without changing story revisions. This is not an emergency alert service.
- ECB: `https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml`. Only the daily dated USD reference value is retained. The decimal string is preserved exactly, including trailing zeros. No rounding, conversion, forecast or named-author material is stored. The synthesis includes attribution, free availability, information-only purpose and the official reference page. ECB supplies a source date, so midnight UTC represents that date, not an asserted intraday publication time. Changes within the same source date have no reliable ordering and do not replace the first observation solely because they arrived later.

- CSO MUM01 and Eurostat `une_rt_m`: fixed, reviewed unemployment series. Each series has one ongoing story. A dated snapshot replay is a no-op, and a material change to the reported month or rate advances the existing story.
- Oireachtas legislation: fixed endpoint and an application-owned 45-day query limited to enacted legislation. One story per act number and year. Store the signing date separately from the registry update and link to the original bill record.

Transport uses HTTPS with platform certificate validation, no environment proxy, no redirects, 5-second connect and 20-second request limits, an overall 25-second adapter limit, expected media types and a streamed 2 MiB maximum body. Parsers validate the reviewed fields. XML DTDs/entities, missing or duplicate USD values, malformed dates, out-of-range numbers and unsafe event links are rejected. Raw response bodies are never stored or logged. The [source policy](../docs/sources.md#scheduled-public-data) describes each new projection.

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

The local editorial pilot accepts original bilingual factual summaries from
Agência Brasil, Agência Câmara, CSO Ireland, the Houses of the Oireachtas
Service, Eurostat, 360info, Global Voices and ESRI. The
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
  "first_party": true,
  "published": "2026-03-19T00:00:00Z",
  "publication_date_only": true
}]
```

In this synthetic example the publication time is unknown. A date-only brief
uses midnight UTC as a storage convention without displaying an hour. Review
each brief's uncertainty and distinguish planned developments from completed ones.
This curated path is independent of scheduled data collection.

A brief may add an `article` with the same structure in `en` and `pt-BR`. Write
original text and keep every figure traceable to a cited source.

```json
"article": {
  "en": {
    "points": ["One short fact per item."],
    "sections": [{ "heading": "What changed", "paragraphs": ["Original text."] }],
    "table": { "columns": ["Before", "Now"], "rows": [["Places", "8", "10"]] },
    "unknowns": ["What the sources do not say."]
  },
  "pt-BR": { "…": "the same number of items, sections, rows and sources" }
}
```

`table` is optional. A section takes `sources` and the table takes `source`,
using evidence identifiers of the same story. Leave them out to cite the
publication of this brief. The import rejects unknown evidence, markup and
languages that do not match. The article belongs to one revision. Repeated
coverage keeps it, and a new material change replaces it or, without a new
article, removes it.

For CSO, use the canonical release overview. For an Oireachtas debate,
use the dated sitting PDF at the page containing the outcome. Use a single
reviewed report per cited page and check for the same proceeding before entering
a different page reference. For Eurostat, use the canonical dated release.
For 360info, use the original article and credit the named author with
360info. Skip items with unclear authorship, partner content or a conflicting
license. Summarize research and attributed interpretation separately.
Agência Brasil, Agência Câmara, Global Voices and ESRI require
`"first_party": true` after the operator has checked the original byline and
item-level terms. An older JSON file for one of these publishers needs this
field before another import. Global Voices briefs use the original English
`globalvoices.org/YYYY/MM/DD/slug/` URL and its publication date. An explicit
`false` rejects a brief from any publisher. The [editorial review list](../docs/sources.md#editorial-review-list)
offers links to check independently of the importer.

ESRI briefs accept only the two reviewed publication pages for SUSTAT149 and
RS247, with the recorded bylines and CC BY 4.0 notices on their report PDFs.
Describe any modeled estimates as such. Press releases and other institute
publications need their own review before import. Use the
[local edition checklist](../docs/editorial-edition-checklist.md) to record
provenance, replay and coverage.

### Editorial priority

The optional brief field `priority` applies to the material development
documented by that brief. Use the affected people, scale and timing of the
confirmed change as evidence for selecting a priority:

| Value | When to use it |
| --- | --- |
| `urgent` | A confirmed change has an immediate practical consequence, such as a major service being suspended for the next operating day. A precise publication time is required. |
| `consequential` | A material change affects many people, essential services, public policy or a prolonged situation. Explain the effect in the brief. |
| `standard` | Ordinary reviewed newsroom briefs and the scheduled unemployment and legislative records. |
| `routine` | Low-impact observations or reference material such as the high-volume USGS and daily ECB series. |

Unfiltered Home leads with urgent developments for 24 hours after publication.
Consequential developments and older urgent developments take precedence for
seven days. Within those tiers, followed topics and unread material changes
guide ordering. Ordinary stories from the last 30 days are ordered in rounds
of up to two per publisher, including reports from different registry channels
of the same publisher. Use the publisher cited on the latest material revision,
so corroborating coverage does not take another slot. Within each round the
last seven days of standard reporting come first, followed by material
recency and a stable story ID.
Older ordinary stories follow chronologically. Pagination uses the same ranked
edition. Search, topic and chronological views receive no editorial boost.
Repeated articles and independent corroboration cannot change priority, the
publication clock of a material revision or a reader cursor. A new priority
can accompany a genuine change to the story. These choices do not create
alerts or infer impact from a technical measurement.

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
