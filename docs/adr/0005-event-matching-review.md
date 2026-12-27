# 0005 Evaluate event candidates before changing ingestion

Status is accepted for offline fixture evaluation.

The worker's official adapters have reviewed source-specific identities. The
fictional wire adapter uses an existing synthetic story key. A shared place
and topic are insufficient to extend that system to general news coverage.
False joins can turn unrelated reports into apparent changes to a reader's
story. False splits can conceal developments the reader is following.

Evaluate a closed set of permitted fictional reports against known event anchors.
Compare the existing identity model with a deterministic selector. A candidate
needs a recognized event kind, the same normalized district and entity, and
compatible occurrence information. Compare event instants using their UTC
offsets. Require a specific occurrence for recurring events. Send ambiguous
matches and missing dates to review. Respect a trusted exact identifier from its
original source. Keep publication ordering and event time separate, and never
use a cluster decision to assert that a disputed report is true.

## Review boundary

Use the local evaluation CLI and an explicit journal path for reversible
join and split decisions about fixture candidates. Record each action against a
corpus version, report ID and anchor ID. Keep earlier decisions and allow an
operator to restore the automated choice. Check rights, district and occurrence
compatibility before accepting a decision. Exact source identities are outside
the fixture review override.

The public OpenAPI contract and PostgreSQL schema need no change for this
evaluation. The journal stores fixture labels only. The worker does not read
the journal or run the evaluator. The evidence, stories, timeline and reader
cursor tables remain owned by the ingestion and reader services.

Before any public or persistent reviewer workflow, review an append-only
PostgreSQL decision log, administrator authorization, rights checks at decision
and apply time, transactional concurrency and validation of every affected
evidence record. Replaying a decision on a published story would require an
explicit migration policy for citations, revisions, bookmarks and read cursors.
Existing exact revisions must remain identifiable. A review API would need
a private administrative surface and a new OpenAPI and desktop transport review.

Activation requires a separate proposal with a larger permitted corpus and
limits on shared entities, date-only sources and delayed corrections.
