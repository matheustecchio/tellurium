# Tellurium

**Beyond the headlines.**

Tellurium groups reporting into evolving stories. A reader can return to the same event, see exactly what changed and check the evidence. Personal context affects optional analysis only.

## Development

The [architecture](docs/architecture.md), [HTTP contract](contracts/openapi.yaml), [design system](DESIGN.md) and [engineering agreement](AGENTS.md) define the initial implementation. The first release is 0.1.0.

- `backend/` contains the Rust API, independent worker and PostgreSQL migrations.
- `frontend/` contains the shared React web app and PWA.
- `desktop/` contains the Tauri 2 host.
- `infra/` contains local deployment configuration.
- `contracts/` contains the versioned REST API description.

Start with [the timetable acceptance case](docs/timetable.md). Set up the [Rust API](backend/README.md), then start the [web client](frontend/README.md). Run the [integrated API regression](contracts/README.md) on a fresh local test database. Use only synthetic fixtures and the deterministic provider during local development. No paid API key is needed. This first increment uses a single demonstration reader and is for loopback development.

MIT license. See [LICENSE](LICENSE).
