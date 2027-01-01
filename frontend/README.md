# Tellurium web reader

A bilingual editorial reader built with strict TypeScript, React and Vite. Public
reporting is the first page: no login wall and no bundled demo news. The backend
provides every headline, revision, source, permission, count and reader state.
Original artwork is illustrative and never a source of reported facts. The six civic illustrations are keyed by story, with general topic artwork available for other sources.

## Setup and checks

Use Node.js 24 LTS and npm. From `frontend/` on Windows:

```powershell
npm.cmd ci
npm.cmd run check:api
npm.cmd run dev
```

This worktree uses **5276** for development and **4276** for production preview and
Playwright. Both Vite modes retain the integration proxy from `/api` to
`http://127.0.0.1:8080`. The root launcher sets `TELLURIUM_API_PORT=18080` and uses 5173/4173 for the web reader. All web API requests are relative `/api/v1` requests;
production hosting needs the equivalent same-origin reverse proxy and an index
fallback for deep links. Do not use the test fixtures as a production fallback.
The isolated frontend checks do not start an API or connect to a shared API port.

```powershell
npm.cmd run format:check
npm.cmd run lint
npm.cmd run test
npm.cmd run check:api
npm.cmd run build
npm.cmd exec playwright -- install chromium
npm.cmd run test:browser
npm.cmd audit
npm.cmd run preview
```

Package scripts use portable `npm`; use `npm.cmd` to invoke npm in Windows
PowerShell. The committed lockfile fixes tool versions. TypeScript remains on 5.9
to satisfy openapi-typescript's declared peer range. API types come directly from
`../contracts/openapi.yaml`: `generate:api` regenerates them; `check:api` detects
drift. Do not manually edit or format `src/api-schema.d.ts`.

## Routes and data

| Path                      | Reader outcome                                                         |
| ------------------------- | ---------------------------------------------------------------------- |
| `/`                       | Public edition, or followed-topic prioritization for signed-in readers |
| `/updates`                | Material changes to stories already read, until the reader opens them  |
| `/latest`                 | Latest reporting across subjects                                       |
| `/following`              | Reporting from followed topics; requires a session                     |
| `/topics`, `/topics/:id`  | Follow controls and a topic edition                                    |
| `/search?q=...&topic=...` | Query and topic filters using the API                                  |
| `/saved`, `/history`      | Server-owned saves and chronological reading history                   |
| `/stories/:id`            | Full reporting, changes, evidence, timeline and optional analysis      |
| `/sources`                | Public source policy and intake health; guarded admin controls         |
| `/login`, `/signup`       | Session authentication and ordinary reader registration                |
| `/settings`               | Account name, EN/pt-BR language and system/light/dark appearance       |
| `/settings/analysis`      | Private provider, write-only key and optional saved context            |

Feed pagination requests `limit=13` and displays twelve stories. The extra row
determines whether another page exists. Offsets align to page boundaries. An
empty page retains a link back if stories disappear. The backend owns ordering,
follow prioritization, history timestamps and saved-time order. Removing a saved
story refreshes the saved edition. Topic identifiers stay equal to the contract's
stable slugs. The Route 24 deep link remains supported alongside all civic stories.

## Transport, identity and privacy

`src/api.ts` exports `webRequest`, the **single web HTTP adapter**. It sets
`credentials: same-origin`, `cache: no-store`, and `X-Tellurium-Client: 1` for every
write, including authentication and DELETE. Typed API functions use the generated
schemas. Failures expose a sanitized status/code, never raw response bodies.
`src/external.ts` independently validates reviewed HTTPS links and opens them with
noopener/noreferrer. In the desktop bundle, `src/native.ts` routes requests through the two narrow Tauri commands. The Rust client owns the API origin, in-memory session and source link allowlist. Failed native calls never retry in the browser. The service worker stays disabled in the webview. See [desktop setup](../desktop/README.md).

`ReaderContext` obtains session identity from the server. Pages wait for session resolution to avoid loading two editions or acknowledging a guest snapshot under a new account. Public reporting remains available to guests.
Changing identity or editorial language remounts the reading surface, discarding
private context and analysis. Signing out clears identity and performs a fresh
navigation. Pagehide unmounts the React tree; a persisted pageshow reloads, so the
browser back/forward cache cannot revive a previous account or reading snapshot. A same-origin BroadcastChannel sends a content-free invalidation on sign-in or sign-out. Other open tabs discard private UI and offer a return link without automatically acknowledging any story under a new account. Offline launches show a retry action before access to private routes.

Only anonymous `tellurium.locale` and `tellurium.theme` preferences may persist in
localStorage. There is no browser storage of API responses, accounts, credentials,
context, analysis or read state. Password/key inputs are cleared when submitted.
The server alone controls sessions, encryption, roles and source/operator policy.

## Reading and analysis invariants

A story is a snapshot. React commits its reporting before `ReadNotice` acknowledges
that exact revision. **Guests never call the read endpoint.** Authenticated failures
leave the facts visible and offer a retry. The arrival snapshot remains unchanged
for the whole visit: saving a read does not hide the visible change. The next visit
fetches a fresh snapshot. A first visit is an explicit baseline; duplicate evidence
stays a citation rather than a new material development. Timeline items retain
previous/new values, status and event time; evidence shows publication time,
attribution and the local record separately. Strings render as text, never HTML.

Analysis is visually separate. Guests use deterministic/local-v1. Authenticated
readers first load their **actual** provider, model and destination; if configuration
cannot be checked, external policy is unavailable or the story disallows AI, the
request stays disabled. Every analysis POST includes the rendered revision,
provider, model, disclosed endpoint for external requests, affirmative consent and only the explicitly supplied context.
No external provider is contacted by the browser. A 409 clears context/consent and
requires a fresh story/configuration before another attempt. There is no silent
retry of external analysis.

Saved context is an editable suggestion button, never implicitly inserted. Samples
are optional, editable and specific to the topic. Edits revoke consent and clear results.
Withdrawing consent also clears the context. Sending a request immediately clears
the draft and consumes the checkbox, even on failure. Every subsequent call requires
a new opt-in. The saved suggestion is unchanged. Identity/story changes and sign-out
discard the panel.
Provider changes never alter reported facts. Results label interpretation and name
the actual provider/model, context use and evidence. Arrival time is not inferred
from Route 24's departure time.

Provider settings expose encrypted-storage and external-enable guards. A blank
key is omitted to preserve the server's write-only credential; an empty saved
context explicitly erases it. Removing key/context uses DELETE and restores local
analysis. If encrypted settings cannot be opened, a separate confirmation enables erasure without decryption. Server policy errors remain visible and retryable. Source intake controls
appear only for an admin, with approval/storage/display guards; official intake
still requires server operator opt-in. No UI can promote an administrator.

### Selected note excerpts

The story analysis panel accepts pasted text or an excerpt from one explicitly chosen Markdown or plain text file. The file picker reads a UTF-8 file of up to 64 KiB in the viewer. The temporary selector hides leading YAML or TOML front matter and common Markdown link targets, embeds and reference definitions. Select text with a mouse, touch or the keyboard, then choose **Use selected text** to copy it into the editable context preview. Edits to the selector never write back to the file. The preview shows its character count alongside the model and destination disclosure. The viewer omits the file name, path metadata and unselected text. The request includes the editable preview as shown after fresh consent for that story revision.

The viewer holds the file text and excerpt in memory. Closing the selector discards the file text. Sending, withdrawing consent, switching providers, changing stories or signing out clears private draft state. The file picker never looks up links, browses a vault, writes a setting or requests broader desktop filesystem capabilities. Saving a reusable profile is a separate action in analysis settings. The existing model projection treats selected text as untrusted context.

## Design and language

The paper uses white/graphite surfaces, fine rules, teal changes and generous
reading measures. Manrope 700/800 is self-hosted from Fontsource; body text uses
Segoe UI/system fonts. A dominant lead and narrower developments column become
one mobile reading sequence. Changes lead the story before its large illustration.
Six original vector treatments distinguish transport, climate, economy, culture,
technology and science. The telescope mark is drawn in `src/brand/telescope.svg`,
independent of the wordmark; there are no external images or image-generation
calls. After changing it, run `npm run generate:icons` (once
`npx playwright install chromium` has run) to rebuild every icon.

`i18n.ts` is a typed EN/pt-BR dictionary for the complete interface, including
errors, consent, accessibility labels, permission states and singular/plural copy.
Intl formats human-readable and UTC timestamps. Editorial requests send `lang`;
the server owns translated reporting and per-field fallback. Source names, models,
URLs, provenance IDs and clock values are preserved verbatim. HTML lang and theme
follow the reader preference; anonymous preferences are local-only. System theme
uses prefers-color-scheme. Keyboard focus, reduced motion, native controls, inline
citations, clipped-until-focused skip navigation and responsive evidence support
accessible reading. Loading, empty, offline, API, source, read and analysis failures
have explicit states.

Controls that write use `aria-disabled` and ignore repeated activation, so
keyboard focus stays on them. When a control removes itself, move focus to a
stable neighbor. The page title follows the section or story, and focused
content scrolls clear of the sticky toolbar. `e2e/accessibility.spec.ts` covers
these rules; speech results are recorded in
[assistive reading verification](../docs/assistive-reading.md).

## Installable offline shell

`public/manifest.webmanifest`, original telescope favicon and 192/512 PNG icons, including a maskable one, and the service
worker make the app installable on supported browsers from their install menu.
The worker is registered only in production. Vite's build step inserts the exact
hashed JS/CSS/font assets into a shell-only precache. **API requests and non-GET
requests are never intercepted or cached.** Only a fixed anonymous shell allowlist
is cached; navigation uses the network and falls back to the cached index/offline
page when disconnected. Old Tellurium shell caches are retired on activation.
Updates wait for existing tabs to close; they never replace an open story snapshot.
Offline mode explains that fresh reporting and personal data require a connection;
it never substitutes an old feed. Deployment must serve the worker at `/sw.js`
with scope `/`; use HTTPS except for local development.

The `/settings` app updates section shows the reader version from
`frontend/package.json` in the shared web and desktop build. The English and
Brazilian Portuguese release notes in `src/i18n.ts` ship with the static shell.
Review both sets of notes when bumping the reader version. The section stays
available when the rest of settings needs a connection. Standard desktop
builds leave package checks and installation disabled. An approved build can
expose manual checks and a per-device startup preference through the
[native update channel](../desktop/README.md#signed-desktop-updates).

## Tests and integration selectors

Vitest/Testing Library tests cover guest isolation, exact revision acknowledgement,
retained changes, duplicate evidence, read/source retries, text safety, empty views,
consent/context isolation, actual destination disclosure, stale configuration,
source AI policy, transport guards, dictionary completeness and anonymous storage.
Playwright runs the **production** preview with isolated API interception and
synthetic-only data. It covers 320/768/1024/1440 layouts, keyboard skipping, no
overflow, axe checks, account creation/login/logout, follows, query filters, saves,
history, settings, EN/pt-BR, dark mode, write-only keys, private profile suggestions,
admin policy controls and offline API-cache isolation. Tests never claim to prove
PostgreSQL persistence, live-source permissions or a real provider call.

Prefer accessible names in the chosen language; stable integration selectors are:

| Target                            | Selector                                                         |
| --------------------------------- | ---------------------------------------------------------------- |
| Lead / story card                 | `[data-story-id="route-24"] h1 a` / `.story-card[data-story-id]` |
| Changes / timeline / local source | `.changes`, `.timeline`, `.source-detail`                        |
| Reading result                    | `.read-status[role="status"]`                                    |
| Analysis context / consent        | `#analysis-context`, `.analysis input[type="checkbox"]`          |
| Note file and excerpt selector    | `#analysis-note-file`, `#analysis-note-selection`                |
| Disclosed configuration / request | `.provider-disclosure`, `.analysis button.primary`               |
| Topic follow / source intake row  | `[data-topic-id]`, `[data-source-id]`                            |
| Locale / account preferences      | `#header-lang`, `#name`, `#locale`, `#theme`                     |
| Provider controls                 | `#provider`, `#model`, `#api-key`, `#profile-context`            |
| Search                            | `#search-q`, `#search-topic`, `form[role="search"]`              |

`e2e/mock-api.ts` and `src/fixtures.ts` are imported by tests only. Screenshots and
failure traces are ignored outputs in `test-results/`. For combined checks, use
isolated accounts, the backend fixture worker and the deterministic provider;
keep the initial/duplicate/material-change sequence controlled by the harness.
Check a returning reader's 08:15 → 08:35 snapshot before leaving, then revisit to
verify the marker clears while the timeline remains. Verify session isolation and
source/admin/provider failures against the real backend separately.
