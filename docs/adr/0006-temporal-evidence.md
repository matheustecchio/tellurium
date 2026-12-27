# 0006 Require evidence for material clock changes

Status is accepted for the reviewed adapters and synthetic evaluation.

Event candidate windows describe plausible identity. A time inside a matching
window can still be an estimate. Preserve the reported event time alongside
the independent publication time and mark how the source supplied it. A
corroborating estimate or an undated report can add evidence. An existing
canonical clock changes only on a correction explicitly identified by an
approved adapter. A scheduled, observed or date-only value can establish an
event clock when the story has none.

The Route 24 correction is an explicit schedule change. A reviewed USGS
catalog entry can replace the catalog time for its own stable event identifier.
An automatic USGS time is an estimate. The ECB date represents a day, while
its UTC timestamp is a representation detail. Where a structured report
repeats the event time alongside other facts, compare the non-time facts
independently.

## Database and contract

Add the reported event time and its classification to evidence. Legacy
citation rows carry an unrecorded classification because their per-source
event time cannot be recovered from the current story. The existing event
clock and publication timestamps remain available. Record pure clock
revisions so subsequent localized fact comparisons can still find the most
recent fact values.

Expose these fields as optional additions in the existing evidence and
development responses. The desktop continues to use the same allowlisted
REST routes. Event time is shown independently from publication time in
source details. Timeline clock changes label before and after values. The
reader cursor still acknowledges its exact revision.

Retain the existing source policy checks, evidence identities and publication
watermark. Apply the clock rule only after those checks. Broader matching
continues in the offline evaluator.
