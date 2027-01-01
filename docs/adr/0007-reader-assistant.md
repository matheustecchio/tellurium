# ADR 0007 · Let readers bring their own assistant

Accepted on 2026-12-31. Replaces [ADR 0003](0003-analysis-boundary.md).

## Context

The in-app analysis added a form, provider settings, encrypted keys, private
context, budgets and a model transport. Readers who want an analysis already
have an assistant they trust, with their own context and subscription.

## Decision

Remove the analysis and its provider settings from every part of the product.
Give each story a short public number and offer a read-only
[assistant endpoint](../assistant.md) that returns stories by number. The
endpoint serves visible stories when all of their sources permit external
model use. It enforces missing grants and local-only restrictions for both
lookup and listing.

## Consequences

Tellurium sends nothing to a model. Migration 0019 preserves encrypted provider
settings and budgets saved by earlier versions. Retirement of those records
requires a separate decision and a verified recovery plan. The quality of an
analysis depends on the reader's assistant. Story numbers are permanent, so a
number is never given to another story, even after a deletion.
