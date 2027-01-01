# ADR 0003 · Treat interpretation as a separate, consented operation

Accepted for 0.1.0. Replaced by [ADR 0007](0007-reader-assistant.md) on 2026-12-31.

## Context

Readers have different interests and may choose an external model. They need a stable account of the event, control over private context and an explicit destination. A provider may produce unsupported claims even when the response has a valid structure.

## Decision

Use the `AnalysisProvider` interface with a deterministic default and an optional compatible transport. Store credentials and profile text as separate authenticated encrypted fields bound to the reader and destination. The server returns a key-presence indicator and the reader's editable profile through a private, uncached endpoint. It never returns a stored API key.

Use the current reporting revision, citation policy, displayed provider, model, endpoint and explicit consent as dispatch conditions. Send a limited projection of cited evidence and the reviewed context. Treat every input as untrusted text. Server code renders the factual observation. The model can return tentative relevance, a question and a bounded subset of known evidence IDs. It has no tools and cannot update reporting.

## Consequences

Fixtures and consented unsaved local analysis work without an encryption key. The server must have a valid key to store credentials or personal context. Changing the storage key or destination can require revocation and re-entry. Shape and wording checks cannot establish semantic truth. A provider cannot be assumed to have access to another application's conversation history. Future [local inference](https://github.com/matheustecchio/tellurium/issues/11) and [selected notes](https://github.com/matheustecchio/tellurium/issues/12) require explicit reader control.
