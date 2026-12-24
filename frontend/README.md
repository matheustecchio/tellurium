# Tellurium web client

Milestone 1 is an editorial front page at `/` and one developing story at
`/stories/route-24`. All displayed reporting, source counts, dates, revisions and
reader state come from the API. This stage accepts an existing authenticated
session. Guests can read without sending a private acknowledgement. The account
screens and full edition follow in the web PR.

## Local setup

Use Node.js 22.12 or newer and npm. This checkout was verified on Windows with
Node 26.13 and npm 11.20. Run these commands from `frontend/`:

```powershell
npm.cmd ci
npm.cmd run generate:api
npm.cmd run dev
```

The development server serves `http://127.0.0.1:5173`. Both development and preview
proxy `/api` to `http://127.0.0.1:8080`; the client always requests same-origin
`/api/v1`. Start the real backend separately with its documented database and
fixtures. The web client does not ingest fixtures or backdate reads.

```powershell
npm.cmd run build
npm.cmd run preview
```

Preview serves the production bundle at `http://127.0.0.1:4173`. Deployment needs
an equivalent same-origin API reverse proxy and an index fallback for browser
paths; Vite preview is a local verification server.

## Contract and module boundaries

`src/api-schema.d.ts` is generated directly from `../contracts/openapi.yaml` by
openapi-typescript. Do not edit or format that generated file. `src/api.ts` uses
its schema and operation types for every payload. Regenerate after a lead-owned
contract change and commit the resulting type changes with the lockfile.

```powershell
npm.cmd run generate:api
npm.cmd run check:api
```

Generation is deterministic with the committed lockfile; `check:api` fails when
the generated file differs. TypeScript remains on 5.9 because the current
openapi-typescript 7.13 declares a TypeScript `^5.x` peer. Vite 8, React plugin 6,
Vitest 5, jsdom 31 and ESLint 10 are used without bypassing peer requirements.

`App` owns loading and failure states. `Home` and `StoryPage` render reporting;
`StoryReporting` owns acknowledgement, timeline and local citation inspection.
`AnalysisPanel` is the optional interpretation boundary. Test fixtures are only
imported by tests and never used as production data.

## Reading, evidence and interpretation

The cited detail includes the individual source observation when available.
For date-only publication metadata the browser omits the midnight placeholder.

- Fetching a story does not advance reading state. After React successfully
  commits the story, a separate effect checks the session. For an authenticated
  reader, it acknowledges the exact rendered revision
  through `PUT /stories/{id}/read`. It never uses a later revision from another
  request. Failure leaves the reporting visible and offers an isolated retry.
- The received snapshot stays unchanged for the visit, including the previous
  values and changes since arrival. Returning through a page link or reloading
  fetches a fresh snapshot; there is no polling that replaces an open story.
- First visits show an explicit baseline. Later visits show material changes;
  a duplicate source does not become an extra timeline entry or unread update.
  The backend remains authoritative for cursor monotonicity and deduplication.
- Every timeline item preserves status, previous/new values, event time and a
  local source inspector. Publication time is labeled separately. React renders
  source strings as plain text; the client never interprets source HTML or
  navigates to unreviewed evidence URLs. Citation fetch failures are retryable.
- Analysis is never automatic. The reader can edit, clear or omit context and
  choose a commuter or cyclist sample. Consent is required before the explicit
  POST. Editing context resets consent and clears the previous result. Each
  submission consumes that consent and clears the draft. Only the local
  deterministic model is requested with the rendered revision. The result
  names the provider, model and evidence. The server-rendered observation,
  possible relevance and optional question are displayed separately. Analysis never changes facts
  or acknowledges a revision. The API has no analysis revision field, so the
  server determines which reporting is analyzed at request time.
- Context is held only in component memory. No localStorage, sessionStorage,
  analytics, context URLs, credentials or provider requests to other origins.
  Arrival time is not inferred from departure time.

## Design and accessibility

Manrope 700/800 is self-hosted through `@fontsource/manrope`. Controls and reading
text use Segoe UI/system fonts. The palette follows `DESIGN.md`: white paper,
graphite ink, muted gray, teal changes and fine rules. A wide lead column and a
narrow developments column become one reading sequence on mobile. Changes appear
before the large story illustration for returning readers.

`src/Illustrations.tsx` contains original SVG artwork: a replaceable Earth
observation satellite with two solar arrays and a teal optical aperture, plus the
fictional Route 24 harbour scene. These assets are independent of the wordmark;
no external imagery or generation services are used. The scene is illustrative,
not a claim about a real geography or journey time.

Native links, buttons, labels, an initially clipped skip link, visible keyboard
focus, text status labels and reduced-motion handling support keyboard use.
Loading, empty, not-found, offline/API failure, read failure, source failure and
analysis failure have explicit states. Evidence details expand inline without a
focus trap. The app has no background refresh, overlays or unimplemented controls.

Internationalization starts with `src/i18n.ts`: an explicit `en-GB` locale, shared
copy and Intl date/time formatters; document language is declared in HTML. UTC is
explicit for reporting timestamps, while timetable values remain verbatim local
clock values from the API. Before adding another language, move the remaining
component-local labels into the same typed dictionary, add localized plural rules
and a locale provider, and test long translations and text resizing. Do not
translate or rewrite source reporting on the client.

## Verification

```powershell
npm.cmd run lint
npm.cmd run format:check
npm.cmd run test
npm.cmd run check:api
npm.cmd run build
npm.cmd exec playwright -- install chromium
npm.cmd run test:browser
npm.cmd audit
```

Vitest/Testing Library tests exercise exact-revision acknowledgement after render,
retained snapshots, baseline/no-change views, read retries, home/API failures,
empty reporting, local citations, untrusted text, source retries and optional
analysis consent/context isolation. Playwright runs the actual production preview
with isolated API interception at 320, 768, 1024 and 1440 pixels. It verifies
keyboard skipping, no horizontal overflow, zero axe violations, source inspection,
explicit analysis POST, empty browser storage, no browser exceptions and a fresh
view/context after leaving. Screenshots/traces go to ignored `test-results/`.
Mocked tests do not establish backend persistence or real provider behavior.

For integrated browser checks, use local synthetic fixtures and the deterministic
provider only. Keep the fixture/read sequence controlled by the backend harness:
initial/baseline, duplicate confirmation (same timeline/unread state), material
change (08:15 to 08:35), then revisit (marker cleared, timeline preserved). Capture
the change summary before navigating away; visiting the story acknowledges its
rendered revision. Inspect the local citation and compare editable commuter and
cyclist samples only after separate consent. No external publication, paid calls,
real personal context or public fixture-control routes are needed. Orca browser
commands can inspect the local app; automated tests use isolated Chromium pages.
