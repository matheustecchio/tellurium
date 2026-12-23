# REST contract

Use Node.js 24 LTS or later. Run `npm ci` here and `npm test` to validate the OpenAPI definition and response assertions. The application serves the API under `/api/v1`. All times are RFC 3339. JSON field names use snake case.

## Integrated timetable regression

Use a **dedicated, initially empty** local development database. The test writes synthetic data and acknowledges a revision. It never resets the database. Set `DATABASE_URL` identically in both terminals. From the backend directory, run `cargo build --locked --bins` and start `cargo run --locked --bin api`. In a second terminal, from this directory run `npm run test:timetable`.

The test drives the fixture executable, calls each operation over HTTP and validates the real JSON responses against OpenAPI. Set `FIXTURE_BIN` to an absolute path for a custom Cargo target directory, and `TEST_API_URL` to a loopback API root ending in `/api/v1/` for a different port. See [the scenario](../docs/timetable.md).
