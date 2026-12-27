# Offline event matching evaluation

[ADR 0005](adr/0005-event-matching-review.md) defines the evaluator, the scope
of a review decision and the activation requirements.

## Corpus and replay

The [MIT-licensed fixture v1](../backend/fixtures/event-matching-v1.json) has a
tuning set of two anchors and three reports and a holdout with nine anchors and
20 reports. Two holdout reports have no processing permission and are excluded
before matching. Reports have invented English or Brazilian Portuguese
headlines, canonical state values and labeled truth. Setup includes a repeated
bus timetable, multiple radio signals, a disputed report, a stale publication,
an official-style exact timestamp correction, two hearings with the same venue
and overlapping times, Brazilian and UTC offsets, and date-only or undated reports.
The comparator consumes structured district, entity and event kind fields.
These fixtures do not establish extraction quality from general articles.

The legacy comparison models accepted adapter-provided identities and the
fictional wire's exact place and subject key. The candidate comparison selects a
unique compatible anchor using normalized entities, event kind and a 45-minute
window. It requires the occurrence label for recurring slots and uses the exact
source identity when present. Dates are compared using UTC instants. Labels are
used for scoring only.

```sh
cargo run --locked --manifest-path backend/Cargo.toml --bin event_matching -- evaluate original
cargo run --locked --manifest-path backend/Cargo.toml --bin event_matching -- evaluate shuffled
cargo test --locked --manifest-path backend/Cargo.toml --bin event_matching
```

The shuffled run reverses the anchors, perturbs report arrival and replays
duplicate evidence IDs. It compares assignments, metrics and review queues
against the original run. The ordinary PostgreSQL timetable and worker suites
verify that replay retains citations and reader cursors and advances the Route
24 timeline once for the 08:15 to 08:35 change. The worker integration also
acknowledges the radio story, replays its reports in reverse order, and inserts a
similar Southbank event while preserving the original cursor, timeline and citations.

## Frozen holdout results for v1

Precision and recall compare all eligible report and anchor pairs with the
expected event. Split counts count distinct expected events represented in
multiple clusters. Merge counts count distinct predicted clusters with mixed
truth. The language rows count pairs for that language or cross-language pairs
and can overlap when counting individual clusters.

| Pair language | Legacy precision | Legacy recall | Candidate precision | Candidate recall | Legacy merges / splits | Candidate merges / splits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 50% | 27.5% | 100% | 70% | 2 / 8 | 0 / 4 |
| English | 50% | 73.3% | 100% | 80% | 2 / 3 | 0 / 2 |
| Brazilian Portuguese | N/A | 0% | 100% | 33.3% | 0 / 1 | 0 / 1 |
| Cross-language | N/A | 0% | 100% | 68.2% | 0 / 6 | 0 / 3 |

N/A means the legacy comparison predicted zero same-event pairs in that group.
The candidate found 28 of 40 true pairs, up from 11. False pairs fell from 11 to
zero. The simulated materiality replay reduced false updates from three to two
and recovered one missed update on the corrected second hearing. The two
remaining false updates both come from a later report differing only in its
estimate of when a radio signal occurred. Time identity and time corrections
need separate evidence rules before enabling broader matching. Four reports
stay separate and enter review because a date, an occurrence label or an
unambiguous anchor is missing.

## Review a fixture candidate

Use an operator-owned directory for the local JSON Lines journal. The commands
below show an explicit attachment and separation of the same ambiguous report.

```sh
cargo run --locked --manifest-path backend/Cargo.toml --bin event_matching -- review .local/matching-reviews.jsonl join radio-ambiguous radio-second
cargo run --locked --manifest-path backend/Cargo.toml --bin event_matching -- evaluate original .local/matching-reviews.jsonl
cargo run --locked --manifest-path backend/Cargo.toml --bin event_matching -- review .local/matching-reviews.jsonl split radio-ambiguous radio-second
cargo run --locked --manifest-path backend/Cargo.toml --bin event_matching -- review .local/matching-reviews.jsonl reset radio-ambiguous radio-second
```

Each decision appends a numbered entry with its UTC time, corpus version, report
ID and chosen anchor. Records serialize under a file lock. A reset restores the
algorithm's decision and leaves the earlier decisions visible. The evaluator
rejects a corrupt, incomplete or incompatible journal. Preserve the journal
when investigating a failed write and use a verified prior copy for replay.
The review path refuses cross-district or conflicting recurring slots, protected
exact identities and prohibited sources.

The v1 review kept broader matching in the evaluator pending a larger corpus
and evidence rules for time corrections. The worker uses its reviewed adapters.

## Event-time evidence in v2

[ADR 0006](adr/0006-temporal-evidence.md) defines how the reviewed adapters
distinguish event time from publication time. Use `--v2` to select the
[expanded fixture corpus](../backend/fixtures/event-matching-v2.json).
The original v1 commands and review journals continue to use v1.

```sh
cargo run --locked --manifest-path backend/Cargo.toml --bin event_matching -- --v2 evaluate original
cargo run --locked --manifest-path backend/Cargo.toml --bin event_matching -- --v2 evaluate shuffled
```

The expanded holdout adds five reports. It covers a later exact clock
correction, an estimated tide reading, conflicting older coverage, an
undated report and a recurring hearing in a different district.
The same selector and reports produce three false material changes under
the previous time rule and zero with classified event times. Both v1 radio
estimates and the v2 tide estimate stay in evidence. All labeled material
revisions reach the intended event. Original and shuffled outputs agree.

| Pair language | Correct pairs | False pairs | Precision | Recall | Merged clusters / split events |
| --- | ---: | ---: | ---: | ---: | ---: |
| All | 36 | 0 | 100% | 67.9% | 0 / 5 |
| English | 14 | 0 | 100% | 82.4% | 0 / 2 |
| Brazilian Portuguese | 2 | 0 | 100% | 33.3% | 0 / 3 |
| Cross-language | 20 | 0 | 100% | 66.7% | 0 / 4 |

The regression gates require zero false pairs, zero false or missed material
revisions and stable output under replay. Five uncertain reports still need
review. Broader intake requires a larger permitted corpus and at least 90%
recall in English, Brazilian Portuguese and cross-language evaluation with
no false joins across districts or recurring slots. The current measurements
support using the clock rule in reviewed adapters and keeping candidate
matching offline.

The PostgreSQL regression checks the canonical event clock, source timestamps,
an unchanged reader cursor after estimated reports and one later clock
revision with its previous value, new value, status and citation. The
watermark preserves older coverage as evidence. Verify upgrade behavior
with the timetable tests before enabling the migration on a retained edition.
