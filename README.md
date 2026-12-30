# Tellurium

**Beyond the headlines.**

Tellurium groups reports into evolving stories. Follow a topic, check what changed since your last visit and inspect the evidence behind each development. Reporting, general context and optional interpretation have distinct labels. The reader works in English and Brazilian Portuguese.

![Tellurium front page with the fictional Northbank observatory story](docs/proof/front-page.png)

## Run 0.1.0 locally

The default edition uses six fictional stories, three synthetic publishers and a deterministic analysis provider. No paid API key or live feed is required. Run commands from the repository root. In Windows PowerShell, use `npm.cmd` for `npm`.

### Docker Compose

Install Node.js 24 LTS or later and Docker with the Compose plugin and Linux containers. Run the following in a fresh checkout.

```sh
node scripts/init-env.mjs
docker compose config --quiet
docker compose up --build --wait
docker compose ps
```

Open [the reader](http://127.0.0.1:4173/) and [API health](http://127.0.0.1:4173/api/v1/health). The generator preserves an existing `.env`. Keep that file and the matching database backup private. Use `docker compose down` to stop the stack while keeping the data volume. Services listen on loopback. Change `WEB_PORT` or `DB_PORT` in `.env` if a port is occupied.

The web server proxies the API. Axum and the independent Tokio worker share PostgreSQL. Closing a tab or desktop window leaves both processes running. The worker polls every 15 minutes by default and checks source permissions before processing.

### Native development

Install Rust stable, Node.js 24 LTS or later and PostgreSQL 18 tools. On Linux, also install a C toolchain, pkg-config and OpenSSL development headers. Run as a regular user with `initdb` and `pg_ctl` on PATH, or set `PG_BIN` to their directory.

```sh
node scripts/init-env.mjs
npm ci --prefix frontend
npm run build --prefix frontend
node scripts/dev.mjs --local-db --preview
```

This starts a private development cluster in `.local/native-db` on port 55439, the API on 18080, the worker and the production reader on 4173. Use `node scripts/dev.mjs --local-db` for Vite on 5173. Stop the launcher with Ctrl+C. To use an existing development database, set `DATABASE_URL` privately and omit `--local-db`. The launcher disables hosted AI.

Add `--live-sources` with `--local-db` to start the independent Rust live
worker alongside the fixture worker. Enable each approved source separately
in the administrator's Sources view. The default live interval is 15 minutes.
Set `AI_LOCAL_PORT` and `AI_LOCAL_MODEL` for the same launcher to use an
already installed [loopback model](backend/PROVIDERS.md#model-on-the-api-host) on demand.

## Explore the reader

1. Read the public edition or create an account with a fictional email and a passphrase of at least 12 characters. New accounts are ordinary readers.
2. Follow **Transport** under **Topics**. Return to the front page, open Route 24, inspect its timeline and expand a source. Save the story and find it under **Saved** and **History**.
3. Try **Commuter** and **Cyclist** under the analysis section. Edit the sample, check the destination and explicitly consent for each request. The reported departure stays the same. Arrival time is unknown.
4. Open **What changed** for material updates to stories you already read. The fixture worker loads the completed edition on the first run. For a live sequence, follow the [guided timetable walkthrough](docs/timetable.md#try-it-in-a-browser). It uses an isolated test schema and advances through the 07:00 read, the duplicate and the correction.
5. Choose **PT-BR** or English and a light, dark or system theme. Signed-in preferences follow your account. **Sources** shows permissions, intake state and health.

### Walk through the changing story

With the native prerequisites above, install the test browser once and start a guided demonstration in its own local database. No pre-created database or account is required.

```sh
npm ci --prefix tests
cd tests
npx playwright install chromium
cd ..
npm run tour --prefix tests -- --local-db
```

Append `--pt-BR` for the Brazilian Portuguese guide. If the native production preview is already running with the current binaries and web assets, append `--skip-build` as well. Press Enter after each stop. The temporary server listens on loopback and is removed after the tour. See [the complete instructions](docs/timetable.md#try-it-in-a-browser).

![Route 24 change with its original fictional bulletin](docs/proof/material-change.png)

## Browser, mobile and Windows

The [React reader](frontend/README.md) runs independently of Tauri. Use a supported browser's install action on localhost or HTTPS for the PWA. Its offline shell stores only static assets. Current reporting and private account information require the API. See the [mobile view](docs/proof/edition-mobile.png).

For Windows, follow the [Tauri 2 build instructions](desktop/README.md). With native development, the executable uses the loopback API on port 18080. When using Compose, set `TELLURIUM_API_ORIGIN` to `http://127.0.0.1:4173` in the launching shell. The [packaged reader](docs/proof/desktop.png) keeps its session in Rust memory.

## Source and analysis policy

[The source register](docs/sources.md) documents the evaluated USGS and ECB datasets, attribution and permitted fields. Both official adapters start disabled. GDELT remains a discovery candidate with processing disabled. The application never retrieves linked publisher pages. See [ingestion](backend/INGESTION.md) for scheduling, retries and the separate operator and administrator controls.

The [provider interface](backend/PROVIDERS.md) supports local deterministic interpretation and an operator-allowlisted OpenAI-compatible endpoint. External calls are off by default. A reader can save an encrypted key and context when storage is configured. Each request uses only explicit context. A provider has no assumed access to chat history or personal notes.

## Engineering

| Goal | Start here |
| --- | --- |
| Understand the processes, data model and decisions | [Architecture](docs/architecture.md) · [Integration boundaries](docs/integration.md) |
| Run or change the REST API | [Backend](backend/README.md) · [OpenAPI](contracts/openapi.yaml) · [Contract tests](contracts/README.md) |
| Run the checks and review evidence | [Operations](docs/operations.md) · [Test runner](tests/README.md) · [Verification](docs/review.md) |
| Contribute | [Engineering agreement](AGENTS.md) · [Design system](DESIGN.md) · [Follow-up issues](https://github.com/matheustecchio/tellurium/issues/10) |

Use the [dedicated integration database](docs/operations.md#native-integrated-checks) for destructive test setup. The runner creates and removes only its own disposable schemas. For infrastructure boundaries and recovery, see [local operations](docs/operations.md). This release is intended for private development and evaluation. No public deployment or distribution certificate is configured.

[MIT license](LICENSE).
