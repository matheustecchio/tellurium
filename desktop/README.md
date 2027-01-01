# Tellurium desktop

Tauri 2 packages the existing bilingual React reader from `frontend/dist`; there is no second UI. The telescope icons are generated from `frontend/src/brand/telescope.svg` by `npm run generate:icons` in `frontend/`, after `npm ci` and `npx playwright install chromium` there. The command writes the four files listed in `tauri.conf.json` along with the web icons.

## Windows prerequisites and build

See the [disposable distribution rehearsal](../docs/desktop-distribution.md)
for current-user installation, upgrade and removal checks and the signing gate.

Use Windows 10/11, current stable Rust MSVC, Visual Studio C++ Build Tools with Windows SDK, Node 24 LTS or newer, npm, and Microsoft Edge WebView2 Runtime. No global Tauri CLI is needed. The NSIS bundler downloads its build tools on first use; it does not install the application. Use the standalone release executable for a local smoke test. No database or backend is needed to compile or run the isolated native tests.

From the repository root:

```powershell
npm.cmd ci --prefix frontend
npm.cmd run build --prefix frontend
npm.cmd ci --prefix desktop
cargo fmt --manifest-path desktop/src-tauri/Cargo.toml --check
cargo clippy --locked --manifest-path desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path desktop/src-tauri/Cargo.toml
```

From `desktop/`, create the production executable and current-user NSIS package:

```powershell
npm.cmd run tauri -- build --bundles nsis -- --locked
```

The build hook repeats `npm ci` and `npm run build` in the same `frontend/`, then embeds that exact `dist`. Outputs are ignored under `desktop/src-tauri/target/release/` (executable) and `target/release/bundle/nsis/` (installer). No installers, target files, credentials or runtime data belong in Git. Cargo and npm lockfiles are committed. The installer is a local unsigned development distribution, not a published release or a code-signed Windows product.

## Operator configuration

Before launching the executable, an operator may set `TELLURIUM_API_ORIGIN`. The default is `http://127.0.0.1:18080`, matching `scripts/dev.mjs`. Compose uses `http://127.0.0.1:4173`. Explicit numbered loopback HTTP ports, including test port 18186, are accepted; non-loopback HTTP, credentials, paths, query and fragments are rejected. Operators can select a secure HTTPS origin. The webview cannot select an origin or host. The server must use secure session cookies for HTTPS. Restarting the process forgets the session and approved links.

```powershell
$env:TELLURIUM_API_ORIGIN = 'http://127.0.0.1:18186'
.\desktop\src-tauri\target\release\tellurium-desktop.exe
```

The API and ingestion worker remain independent services. The [integrated Windows check](../tests/README.md#windows-application) uses the packaged application with Axum and PostgreSQL. The native transport tests bind only their own loopback port 18186 and never use the shared service ports or database.

## Native boundary

Only the main local webview receives the global Tauri bridge. The frontend adapter invokes:

```javascript
window.__TAURI__.core.invoke('api_request', { method: 'GET', path: '/api/v1/stories?lang=pt-BR', body: null })
// Returns { status: number, body: string }; body is raw JSON or an empty string.
window.__TAURI__.core.invoke('open_external', { url: approvedEvidenceUrl })
```

Methods and resource shapes are allowlisted against the API contract, including auth, reader preferences, follows, exact-revision reads, bookmarks, source management and health. The [assistant endpoint](../docs/assistant.md) is deliberately absent. The transport validates language choices per route, feed views, page bounds and search length. It rejects duplicate or unknown parameters, queries on routes such as login or account settings, GET bodies, malformed JSON, path escapes, absolute paths and unknown methods. Request paths are capped at 4096 bytes, JSON bodies at 64 KiB, and fully buffered responses at 4 MiB. HTTPS uses Windows native TLS and its certificate trust store, requires TLS 1.2 or newer and retains certificate verification. Requests time out after 30 seconds; redirects and HTTP proxies are disabled. The host sets JSON headers and `X-Tellurium-Client: 1` for writes. Callers cannot supply headers. Only `tellurium_session` is retained from response cookies, in a Rust-only memory slot; headers and tokens are never returned to JavaScript, persisted, logged or sent elsewhere. Requests are serialized so session changes cannot race other calls. Transport failures expose one static sanitized message.

External opening accepts only exact HTTPS evidence links previously returned by a successful story/evidence GET, or terms/license links from reviewed approved entries returned by GET /sources, from the trusted API. Arbitrary URLs, credentials and nonstandard HTTPS ports are rejected. Loading a new story or registry replaces the previous link permissions. Expanding one citation keeps its siblings usable. A session change discards previous approvals. The desktop registry displays pending and rejected source addresses as text. The backend remains responsible for source review and display permission. Synthetic `/api/v1/evidence/...` citations stay within the reader. Native OS browser launching uses a validated URL through a small Rust library, without a shell plugin or a general-purpose command exposed to JavaScript.

The WebView CSP disallows remote scripts, remote network access, objects, frames, base changes and form submissions. Only packaged assets and Tauri IPC are allowed; inline styles support the shared UI. Navigation is limited to the packaged app origin, all child windows and WebView downloads are denied, developer tools are disabled, and the sole capability has no plugin/core grants. Rust owns the constrained updater below. Tauri's asset handler falls back to `index.html` for history routes such as `/stories/route-24` and `/updates`; refreshing a reader route uses the shared frontend router. No operating-system custom URL scheme is registered.

## Signed desktop updates

The standard build leaves package updates disabled. The release channel is
compiled into an approved Windows x64 release build using
`TELLURIUM_UPDATER_MANIFEST` (an HTTPS URL with no credentials, query or fragment)
and `TELLURIUM_UPDATER_PUBLIC_KEY` (the Tellurium updater public-key file contents).
Set both only after the [signed distribution gate](../docs/desktop-distribution.md)
has been reviewed. The API origin and the publisher RSS configuration cannot
select the update channel.

The main window can check, cancel and install the specific version it just
checked. The installer must come from the manifest's HTTPS origin as an NSIS
`-setup.exe`. Rust blocks redirects and sends no reader cookies or API credentials.
It limits the package to 64 MiB with a two-minute download timeout. The Tauri
updater verifies the package signature and its signed version before handing it
to the installer. Cancel is available before installation, including during
download. The checked offer expires after ten minutes. Startup checks are a
local opt-in, and installation always takes an explicit action.

Keep the updater signing key private and separate from any Windows code-signing
identity; [two signing keys](../docs/desktop-distribution.md#two-signing-keys)
sets out who holds each and what happens if one is lost or leaked. Check a signed
installer with [release verification](../docs/desktop-distribution.md#verify-a-release).
Sign and rehearse the candidate in a disposable Windows environment
using an operator-approved release configuration. Use
`tauri signer sign --app-version <version>` if signing a candidate separately, and
verify that the manifest announces the signed version. The default tests use
a synthetic, non-executable payload and public signature fixtures. They accept
the expected signature and reject modified bytes, a different key and a wrong
announced version without launching an installer. A real signed upgrade and
recovery rehearsal are tracked in [#23](https://github.com/matheustecchio/tellurium/issues/23).

## Validation

Native tests also use Tauri's actual asset resolver to verify index fallback and CSP for /stories/route-24 and /updates, and cover contract routes and invalid inputs, approved external links, cookie capture and logout, isolation between transport instances, JSON response buffering, size limits and refusal to follow redirects using a local mock. UI rendering, bilingual interaction and real account/provider flows require the integrated frontend adapter and running backend; the native unit tests cannot substitute for them.

## Integrated Windows verification

On Windows x64, Rust 1.100.1, Tauri CLI 2.13.1 and reqwest 0.13.5 produced a current-user NSIS installer and the [packaged edition](../docs/proof/desktop.png). Native format, Clippy with warnings denied, seven Rust tests and both dependency audits passed. The release executable was launched directly in a fresh WebView2 test profile against a loopback Axum API and PostgreSQL. The verification covered six synthetic stories, login, follow, search, exact read, save, deterministic analysis, Portuguese dark mode, settings, source visibility and logout. A separate web session observed the same saved story, cursor and locale after native changes and remained signed in after desktop logout.

The native check found no session cookie in WebView2, service worker registration or profile in web storage. An unapproved external link failed. Debugging was enabled only for the test child on loopback. Normal launches do not set a debugging port. The installer was built locally without a distribution certificate. Installation, upgrades and removal on clean machines remain in [#23](https://github.com/matheustecchio/tellurium/issues/23). No installer was run or distributed.
