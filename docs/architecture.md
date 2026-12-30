# Tellurium architecture

Tellurium 0.1.0 uses a modular Rust application with two long-lived processes. An Axum API serves readers. A Tokio worker polls approved sources on its own schedule. Both use SQLx and the same PostgreSQL database. The web and desktop readers can close without stopping ingestion.

```mermaid
flowchart LR
    W[Browser / PWA] -->|same-origin /api/v1| N[Web proxy]
    N --> A[Axum API]
    D[Tauri reader] -->|restricted reader commands| R[Native session client]
    D -. approved Windows release build .-> U[Native signed updater]
    R --> A
    A --> P[(PostgreSQL)]
    F[Fictional sources] --> I[Ingestion worker]
    S[Approved official datasets] -. operator and administrator opt-in .-> I
    I --> P
    A --> L[Deterministic interpretation]
  A -. policy and consent .-> R2[Model on API loopback]
    A -. policy and consent .-> E[Allowed compatible endpoint]
```

The [OpenAPI document](../contracts/openapi.yaml) defines the HTTP boundary. Server code lives in [backend/src](../backend/src). Development, Compose and Windows all run the same reporting and analysis logic.

The [desktop update channel](../desktop/README.md#signed-desktop-updates) is
compiled separately from the reader transport. A normal build leaves it
disabled. An approved build checks a fixed HTTPS origin through Rust, validates
the signature and signed version, and starts installation after reader approval.

## From observation to story

1. The worker claims a due source in a short database transaction after checking enablement, source kind, dated review, storage and display permission. It commits the attempt before fetching. Official sources fetch independently with no database locks held during transport. The [registry](sources.md) keeps model use a separate decision.
2. Source-specific adapters normalize permitted fields into a bounded report. Exact provider identifiers group ongoing observations. The fictional wire adapter also normalizes district, entity and event type across different titles. A match needs a supported identity. [Offline evaluation](event-matching.md) measures broader matches and reviews uncertain fixture candidates.
3. Reports are ordered by publication time with a deterministic tie breaker within each official batch and across the local fixture edition. One evidence identity belongs to one source and story. Replays are idempotent. A new source can confirm an earlier statement without changing the material state. A publication watermark prevents late coverage from reverting it.
4. A changed value, certainty or event timestamp advances the story revision. The transaction records previous and new values, source evidence and the announcement time. The event date can be later. ECB date-only data stays date-only at display time.
5. The worker records attempt outcomes, accepted evidence count and retry time. A savepoint isolates a rejected report. The worker defers later reports for that story from that source until retry. Other stories from the same feed and reports from independent sources can still commit. A short transaction lock still serializes editorial writes. The worker verifies the attempt ID, lease and policy epoch before writing. A stopped worker leaves a durable attempt that expires and is recorded as interrupted before retry.

## From story to reader

`visible_stories` hides derived reporting if required storage or display rights are withdrawn, expired or unknown. A restored database remains hidden during [rights reconciliation](recovery.md#restore-and-validation). A source pause affects future intake. The view computes AI eligibility across the story's evidence. Detail reads use a repeatable-read snapshot. The unfiltered home feed prioritizes consequential developments, followed topics and unseen changes. Other recent stories share slots by publisher, including across different ingestion channels. Priority belongs to the material revision and expires with age. Latest remains chronological. [Editorial priority guide](../backend/INGESTION.md#editorial-priority)

An anonymous request has no cursor. First visits establish a baseline. The UI captures the incoming revision and prior read revision, renders the difference and acknowledges that exact revision. The backend serializes acknowledgements against material changes, rejects future revisions and never moves a cursor backward. `/updates` shows only already-read stories with a higher revision. An open page retains its change summary until the user leaves.

## From reader to interpretation

The [analysis module](../backend/PROVIDERS.md) returns a cited observation, interpretation, optional question and evidence identifiers. The server renders the observation from reporting. An adapter may interpret supported evidence, with no mechanism to update a fact or a read cursor. No ingestion path calls a model.

The optional compatible adapter requires a signed-in reader, storage key, an approved operator endpoint, a saved credential, allowed evidence and explicit consent. The client sends the displayed story revision, provider, model and endpoint. The server compares them against current state, rechecks rights, reserves a bounded attempt and uses the configured destination. The final permission check runs under a shared lock that a restrictive rights decision acquires exclusively. Saved context enters the editor only through an explicit reader action. No chat memory is assumed.

The [optional local runtime](../backend/PROVIDERS.md#model-on-the-api-host) is a per-analysis choice. It uses the API process's loopback at an operator-configured port, with the same evidence, revision and consent gates. It does not open the hosted credential store or change the reader's saved provider.

## Process and persistence decisions

- [ADR 0001](adr/0001-story-revisions.md) separates material changes from publications.
- [ADR 0002](adr/0002-server-processes.md) defines process ownership and failure modes.
- [ADR 0003](adr/0003-analysis-boundary.md) describes the analysis and consent boundary.
- [ADR 0004](adr/0004-shared-reader.md) defines browser and native transport.
- [Integration boundaries](integration.md) map the code, migrations and validation commands. [Operations](operations.md) covers the local deployment and test environments.
