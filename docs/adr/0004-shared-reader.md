# ADR 0004 · Ship one reader with two transport adapters

Accepted for 0.1.0.

## Context

The website and the installed app need the same language, accessibility, consent and story behavior. The browser has an origin with an HTTP proxy. A packaged WebView2 application has a local asset origin and a separate application server.

## Decision

Build one React distribution. Web requests use a same-origin path and HttpOnly cookie. The browser service worker caches static assets only. Desktop code detects the native host, disables service-worker registration and calls `api_request` or `open_external`. The Rust client owns the API origin and the in-memory cookie. It validates methods, resource paths, route-specific query parameters, sizes and links. Loading a new story or registry replaces external link approvals. Opening a citation retains the other current references. Session changes clear the approvals. Failed native calls do not retry in the browser.

## Consequences

A standalone browser installation does not load a Tauri library. Closing the desktop process ends its local session context without stopping the server. Desktop builds must be regenerated for frontend changes. A platform installer and a browser installation require different verification. See [Windows checks](../../tests/README.md#windows-application) and [physical mobile checks](https://github.com/matheustecchio/tellurium/issues/22).
