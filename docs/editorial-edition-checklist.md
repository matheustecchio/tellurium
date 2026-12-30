# Local editorial edition checklist

Use this checklist for a private local edition and record the results for
[issue #55](https://github.com/matheustecchio/tellurium/issues/55).

## Review provenance

- [ ] Start with **For editorial review** in Personal RSS. Treat its dated links
  as leads and keep headline-only sources in Personal RSS. See the
  [editorial review list](sources.md#editorial-review-list) and the
  [personal RSS scope](sources.md#personal-rss-reader).
- [ ] Check the original item for the canonical link, publisher, author or
  required credit, publication date, and item-level terms. Confirm first-party
  origin from the original byline and credits before attesting `first_party`
  where required. Skip partner material, unresolved attribution, and expired or
  conflicting grants. Apply the documented [source review](sources.md#editorial-source-review)
  and [restriction process](sources.md#restriction-and-retirement) when rights change.
- [ ] Write an original factual synthesis in English and Brazilian Portuguese.
  Carry through the required credit, license and change notice. Separate event
  time from publication time and distinguish confirmed facts, uncertainty and
  attributed interpretation. Exclude publisher prose and media. Check storage,
  display and model permissions separately in the [source register](sources.md).

## Assemble and inspect the edition

- [ ] Select Brazilian reporting, Irish coverage and international reporting
  across beats and publishers, as permitted by the grants. Identify official
  releases and parliamentary records as primary records. Keep an Irish newsroom
  coverage gap visible when the edition includes only Irish primary records.
- [ ] Reuse the story ID and development values for independent corroboration
  of the same event. Keep a separate credit for each publisher. Give a distinct
  event its own story ID and change the development only for a material change.
  Use the documented [editorial priority](../backend/INGESTION.md#editorial-priority).
- [ ] Confirm that the reviewed sources are enabled and their grants are current
  in the intended private database. Set `DATABASE_URL` privately and
  `ALLOW_LIVE_SOURCES=true` for the import. Run the command from `backend/` with
  one private JSON file in the [brief format](../backend/INGESTION.md#reviewed-editorial-briefs).

  ```sh
  cargo run --locked --bin editorial_import -- /private/reviewed-briefs.json
  ```

- [ ] Check unfiltered Home for a mix of regions, beats and publishers alongside
  routine data. Check Latest for chronological order and inspect story credits,
  source links and primary-record wording in both languages. If the run contains
  corroboration or a material update for a previously read story, check that
  corroboration adds a credit without advancing the revision or adding an Update.
  Check that a material change advances the revision once and appears in Updates
  until the reader acknowledges the exact revision shown. See the
  [reader flow](architecture.md#from-story-to-reader).

## Record local evidence

- [ ] Record the run date, commit, locales and Home sample size. Note the sampled
  publishers and coverage by region and beat, with primary records identified.
  Record the importer’s evidence counts for the first run and its replay, the
  Latest ordering check, any revision checks performed and any gaps.
- [ ] Keep local observations and any sanitized captures with the run record.
  Summarize the observed results for issue #55 without attaching raw feeds,
  article text, reviewed input files, credentials or reader details.

## Local acceptance record

On 2026-12-29 the Rust importer added two original ESRI syntheses and zero
evidence on replay. The first 24 Home stories covered Brazil, Ireland and
international reporting from ten publishers. The first 18 Latest stories were
chronological. Both ESRI stories rendered their original links, bylines and
license in English and Brazilian Portuguese. The Irish legislative cards
displayed the localized official-source label.

| Coverage | Publishers in the Home sample |
| --- | --- |
| Brazil | Agência Brasil (5), Agência Câmara (2) |
| Ireland | Houses of the Oireachtas Service (4), Central Statistics Office Ireland (2), ESRI (2) |
| International | U.S. Geological Survey (3), European Central Bank (2), Eurostat (2), Global Voices (1), 360info (1) |

The sample covered economy (8), public affairs (5), science (5), climate (2),
culture (2), technology (1) and transport (1). Chromium checked the same
reporting in both interface languages. The two ESRI reports each appeared once.

The PostgreSQL suite rejects partner and uncredited briefs, hides items on
expiry or rights withdrawal, and distinguishes publication and event dates.
The editorial and timetable regressions preserve separate citations for
corroborating coverage, keep similar events distinct and advance the reader's
updates once for a material change. Formatting, warning-denied Clippy, locked
Rust build, integrated HTTP and Chromium, and the packaged Windows reader
passed. The preview upgraded its existing PostgreSQL database before importing.

The Irish independent newsroom candidates remain scoped to reviewed personal
RSS. The ESRI items are manually reviewed research reporting. Scheduled intake
continues on its existing approved public-data channels.
