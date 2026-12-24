# REST contract

Use Node.js 24 LTS or later. Run `npm ci` here and `npm test` to validate the OpenAPI definition and response assertions. The application serves the API under `/api/v1`. All times are RFC 3339. JSON field names use snake case.

## Integrated timetable regression

Use a **dedicated, initially empty** local development database. The test writes synthetic data and acknowledges a revision. It never resets the database. Set `DATABASE_URL` identically in both terminals. From the backend directory, run `cargo build --locked --bins` and start `cargo run --locked --bin api`. In a second terminal, from this directory run `npm run test:timetable`.

The test drives the fixture executable, calls each operation over HTTP and validates the real JSON responses against OpenAPI. Set `FIXTURE_BIN` to an absolute path for a custom Cargo target directory, and `TEST_API_URL` to a loopback API root ending in `/api/v1/` for a different port. See [the scenario](../docs/timetable.md).

## Reader and worker regression

Run `npm run test:reader` in the same environment after the timetable case, or against a separate empty test database. Set `ALLOW_EXTERNAL_AI=false`, `ALLOW_LIVE_SOURCES=false` and `SESSION_SECURE=false` on the local API. An optional test-only 32-byte base64 `AI_ENCRYPTION_KEY` also exercises saving and clearing an encrypted profile. The test starts the fixture worker twice, promotes its own synthetic account with the administrator CLI, pauses one fixture source and restores it. Use only a disposable database. Do not connect this harness to an existing installation.

The test runner generates a new password per account, holds cookies in memory and rejects non-loopback origins. Set `WORKER_BIN` and `ADMIN_BIN` for alternative binary locations. The test-only `FIXTURE_READER_ID` is set by the timetable runner for the 07:00 acknowledgement. No external model or feed is needed.
