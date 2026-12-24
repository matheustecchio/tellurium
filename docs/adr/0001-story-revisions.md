# ADR 0001 · Track material revisions independently of publications

Accepted for 0.1.0.

## Context

Several reports about the same event can arrive between visits. A timestamp comparison alone would treat syndication or a corrected publication date as a change.

## Decision

Use stable event identifiers and atomic material revisions. Maintain source-specific evidence identities separately. Compare the canonical factual state under a database lock before appending a revision. Keep both values and link the evidence that supports the transition. A reader stores the highest revision actually seen. History records the time of the visit separately.

## Consequences

The UI can distinguish new evidence from a changed fact and explain a change without paid inference. An adapter needs an explicit event key and materiality policy. Unknown or ambiguous relationships should remain separate until reviewed. A future semantic matcher must demonstrate equivalent behavior on the fixture suite.
