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
endpoint serves everything a guest can read. It ignores the separate source
permission for model use, which covers processing by Tellurium itself.

## Consequences

Tellurium sends nothing to a model and holds no provider secret. Migration 0020
deletes stored provider keys, contexts and budgets. They cannot be recovered
without a backup and its original encryption key. The quality of an analysis
depends on the reader's assistant. Story numbers are permanent, so a number is
never given to another story, even after a deletion.
