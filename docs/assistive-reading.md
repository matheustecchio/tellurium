# Assistive reading verification

The review uses the fictional timetable in English and Brazilian Portuguese,
an independent synthetic reader session and the disputed archive story. The
test environment is Windows build 26300, Chromium for Testing 161.0.8219.4,
WebView2 159.0.4402.78 and Narrator 10.0.26100.10075. English and Brazilian
Portuguese voices are installed. The current review session cannot receive
system audio. Speech verification is tracked in [#40](https://github.com/matheustecchio/tellurium/issues/40).

| Environment | Keyboard, layout or accessibility tree | Spoken output |
| --- | --- | --- |
| Chromium, English | Pass. Skip link, timeline, cited correction, source disclosure, consent and independent session. | Blocked |
| Chromium, Brazilian Portuguese | Pass. Localized values and consent status, 320 px reflow, forced colors, dark appearance, reduced motion and 200% root text. | Blocked |
| Packaged WebView2, English | Pass. Keyboard consent and result focus, source, reader state and local analysis. | Blocked |
| Packaged WebView2, Brazilian Portuguese | Pass. Keyboard consent, disputed story with multiple sources, result focus, privacy and logout. | Blocked |

The 320 px viewport represents a 1280 px desktop content area at 400% zoom.
The browser suite uses scoped forced-color and reduced-motion emulation and
doubles root text size. Verify the equivalent Windows settings and browser zoom
with Narrator in #40.

## What to verify

1. Tab to the skip link and activate it. Focus should land on the main content
   with a visible indicator. Navigate dates, topic controls and settings using
   Tab, Shift+Tab, Enter and Space.
2. Follow the timetable as the sample reader. The 07:00 read remains in history.
   The repeated report at 19:00 leaves the reader caught up. The correction at
   19:05 identifies 08:15 as the previous value and 08:35 as the new value.
   Arrival is still unknown. The archive story labels its conflicting account
   and exposes both sources.
3. Expand a source with Enter from its button. Focus should remain on the
   button while the status reports that the publisher's details are available.
   Confirm the reading order presents the original source, its publication time
   and attribution. On retryable failure, the source error and retry control
   should be reachable in the same section.
4. Read the selected provider, model and destination before enabling consent.
   Use an invented context line, clear it and confirm the request stays
   unavailable until consent. On submit, the field clears, focus stays on the
   request control, completion announces once and another request needs fresh
   consent. Read cited reporting and personalized interpretation separately.
5. Sign out with the sample context field populated. Confirm the guest story has
   an empty field and no result. Check that the separate signed-in fixture
   session still has its own reading place.

The controls provide words for both changed values and a stable status region
for source and interpretation feedback. The request control remains focusable
during and after a request, with its unavailable state exposed to assistive
technology and guarded in the handler. Relative type sizes and wrapping keep
the masthead and navigation usable at larger text sizes.

## Reproduce

Build the backend, frontend and Windows package using the
[local operations instructions](operations.md). Use a disposable database.

```powershell
npm.cmd run test:browser --prefix frontend
npm.cmd run test:tour --prefix tests -- --local-db --skip-build
npm.cmd run test:tour --prefix tests -- --local-db --skip-build --pt-BR
npm.cmd test --prefix tests -- --local-db --skip-build --desktop
```

For the interactive web run, replace `test:tour` with `tour`. Keep the guided
tour and Windows runner separate so they can use their disposable ports and
profiles. See [the Windows reader check](../tests/README.md#windows-application).
Record only synthetic announcements and version information in issue reports.
Record pass, fail or blocked for each speech environment in #40 and link any
defect found before marking the manual verification complete.
