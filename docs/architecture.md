# Architecture

Tellurium 0.1.0 uses a modular monolith with two independent processes. The Rust API serves versioned JSON through Axum. A separate Tokio worker polls permitted sources every 15 minutes by default. Both share PostgreSQL via SQLx. Neither depends on an open website or desktop session. The React app uses same-origin /api/v1 through a development or production proxy. Tauri 2 consumes the same web build.

## Delivery sequence

1. Prove the [timetable case](timetable.md) against PostgreSQL, the REST API and a browser. Use a single development reader for this first slice.
2. Integrate isolated accounts, follows and searches, bounded ingestion, source monitoring, explicit consent and server-side provider configuration. Preserve the same scenario.
3. Verify the shared shell, installable PWA, security boundaries, migrations, production builds and CI. Track unresolved constraints in linked issues.

## Boundaries

The [HTTP contract](../contracts/openapi.yaml) and migrations are lead-owned. Store public facts independently of reader state. An event has one stable id, many evidence items and a sequence of material revisions. A source publication is evidence even when its factual payload duplicates an earlier report. A transaction serializes material changes per story. First visit is a baseline. Each reader acknowledges a specific revision monotonically. Acknowledging a stale view must never hide newer facts.

Synthetic evidence links point to local read-only records. External links must be reviewed HTTPS destinations. Preserve event and publication timestamps separately. Never let a model update facts or reader state. Design notes and tradeoffs live in [ADR 0001](adr/0001-story-revisions.md).
