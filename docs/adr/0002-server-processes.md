# ADR 0002 · Separate ingestion from the HTTP request lifecycle

Accepted for 0.1.0.

## Context

Readers can close every client for hours. Evidence should still arrive and remain inspectable after the next visit. Running ingestion inside requests would tie freshness to visits and increase request latency.

## Decision

Use independent `api` and `worker` executables from the same Rust crate. PostgreSQL holds reporting, source policy, scheduling and per-reader state. Both processes run the same versioned forward migrations on startup. A transaction-scoped advisory lock serializes ingestion cycles, while SQL savepoints let independent valid sources finish. Status counters and the optional heartbeat answer different questions about the progress of the worker and individual sources.

## Consequences

The application can operate on one private server with Compose. A browser, an open desktop app, an orchestration service and a paid model account are unnecessary for scheduled intake. Polling defaults to 900 seconds. Source latency can delay subsequent work. An interrupted cycle can roll back its own audit record. Address those tradeoffs before increasing source volume. See [the worker guide](../../backend/INGESTION.md).
