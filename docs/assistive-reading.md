# Assistive reading verification

The review uses the fictional timetable in English and Brazilian Portuguese,
synthetic reader accounts and the disputed river archive story. Speech
verification is tracked in [#40](https://github.com/matheustecchio/tellurium/issues/40).
Keyboard, layout and accessibility-tree results do not show what a screen reader
says.

## Workspace layout run, 31 December 2026

Windows build 26300, Node 24.24.0, Playwright 1.66.1 with headless Chromium
161.0.8219.4. The production build ran against the mocked API in
`frontend/e2e`. No PostgreSQL, packaged application or screen reader was
available. Dark appearance, forced colors and reduced motion are browser
emulation. The 320 px viewport stands for a 1280 px window at 400% zoom, and
200% text means a doubled root font size.

| Environment | Keyboard, layout or accessibility tree | Spoken output |
| --- | --- | --- |
| Chromium, English | Pass with mocked API. | Blocked |
| Chromium, Brazilian Portuguese | Pass with mocked API. | Blocked |
| Packaged WebView2, English | Not run on the workspace layout. | Blocked |
| Packaged WebView2, Brazilian Portuguese | Not run on the workspace layout. | Blocked |

### What was checked

| Area | Coverage in `frontend/e2e` | Languages |
| --- | --- | --- |
| Skip link and its visible focus | `accessibility.spec.ts` | English |
| Rail expanded, collapsed and in a 1024 x 420 window | `workspace.spec.ts`, `accessibility.spec.ts` | English |
| Mobile menu focus, Escape, outside tap and focus leaving it | `mobile.spec.ts`, `accessibility.spec.ts` | English |
| Toolbar, language selector and section titles | `mobile.spec.ts`, `accessibility.spec.ts` | Menu in both, titles in English |
| Settings sections, save results and provider removal | `editorial.spec.ts`, `accessibility.spec.ts` | English, with a save that switches to Portuguese |
| Topic and save controls: names, descriptions and retained focus | `accessibility.spec.ts` | English |
| Before and after values, source expansion and retry | `editorial.spec.ts`, `accessibility.spec.ts` | Values in both, retry in English |
| Analysis consent, clearing, cancel and provider switch | `editorial.spec.ts`, `accessibility.spec.ts` | English |
| Sign-out leaving no private context or cached content | `mobile.spec.ts` | English |
| Landmarks, axe, 320 px, dark, forced colors, reduced motion | `accessibility.spec.ts` | Both |
| 200% text at 390 and 320 px | `mobile.spec.ts`, `accessibility.spec.ts` | Both |

A one-off Tab walk in Brazilian Portuguese with the rail collapsed, over the
front page, settings and the Route 24 story, followed the visual order and
showed an outline on every stop.

### Stale or blocked

- The WebView2 keyboard results and every result from the earlier masthead
  layout are stale. Rerun the tour and the Windows reader check below.
- All four speech results are blocked until a person listens.
- Real browser zoom, Windows contrast themes and Windows text size have not been
  checked on this layout.
- External provider disclosure has browser coverage with a synthetic endpoint.
  The guided run keeps external analysis disabled, so it cannot be heard there.

### Known limitations

- At 200% text in a narrow window, the closed state of a long option is cut off
  in the language, accent, reading font, search topic and security action
  selectors. The full option is visible when the list opens.
- At 200% text in a narrow window, a long section name in the toolbar breaks
  inside a word.
- The page-level and desktop update controls still drop focus when they are
  replaced or disabled while working.
- A story that fails to load has a level-two heading and no level-one heading.

## Narrator script for #40

One person can run this in about four sessions: Chromium and the Windows app,
each in English and Brazilian Portuguese. Use invented text only and record no
audio that contains private information.

### Prepare

1. Build the backend, frontend and Windows executable using
   [operations](operations.md) and the [desktop guide](../desktop/README.md).
2. Set the Narrator voice to match the language under test. Note the Windows,
   Narrator, Chromium and WebView2 versions and the voice name.
3. Start the tour from the repository root. Add `--pt-BR` for Portuguese.

   ```powershell
   npm.cmd run tour --prefix tests -- --local-db --skip-build
   ```

4. For a Windows app session, open a second PowerShell while the tour waits at
   its first step, then create a new account in the app with invented details.
   This is also the second, independent reader.

   ```powershell
   $env:TELLURIUM_API_ORIGIN = 'http://127.0.0.1:18187'
   .\desktop\src-tauri\target\release\tellurium-desktop.exe
   ```

   Open Route 24 once in the app now, so it records the 08:15 departure.
5. Start Narrator with Ctrl+Win+Enter. Caps Lock+Space toggles scan mode. In
   scan mode, D moves between landmarks and H between headings.

The Chromium session uses the tour window. The app session uses the app. Press
Enter in the terminal to reach tour step 2, then step 3, then step 4. Do not
open the story in the tour window before step 4. In the app, open Route 24 after
step 3. Do rows 13 to 16 while the tour waits at step 5, because pressing Enter
there removes the test data. For a Chromium session, row 16 needs a second
synthetic account created in Edge at `http://127.0.0.1:4187`.

### Listen and record

Record pass, fail or blocked for each row and environment. For a failure, write
the keys pressed, the expected announcement and the words heard.

| # | Do | Expect to hear (English / Brazilian Portuguese) |
| --- | --- | --- |
| 1 | On the front page, press Tab once, then Enter | "Skip to content" / "Pular para o conteúdo", then the main region |
| 2 | Scan with D | The "News edition" / "Edição de notícias" navigation, the banner and the main region |
| 3 | Tab to the rail toggle, press Enter twice | "Collapse navigation", "Expand navigation" / "Recolher navegação", "Expandir navegação". Rail links keep their names while collapsed |
| 4 | Open History, then Latest, from the rail | The current page is stated. In a browser, the tab title names the section |
| 5 | Open Topics, Tab to a Follow button and press it | "Follow" / "Seguir" with the topic name, then the new pressed state. Focus stays on the button |
| 6 | At tour step 2, open What changed | "You're caught up" / "Está tudo em dia" |
| 7 | At step 4, read Route 24 by headings and lines | "Previous value 08:15. New value 08:35." / "Valor anterior 08:15. Novo valor 08:35." Arrival is stated as not established |
| 8 | Expand the bulletin under the change with Enter, collapsing it first if it is open | Focus stays on the button. "Source details from Harbour Transit are available." / "Detalhes da fonte Harbour Transit disponíveis." once, then publisher, title, attribution and publication time |
| 9 | Tab to the analysis controls | Provider, model and destination before consent. The request button is unavailable |
| 10 | Choose a sample, check consent, then clear the context | Clearing empties the field, unchecks consent and leaves the request unavailable |
| 11 | Enter an invented sentence, consent and request | "Interpretation ready. Sending again requires new consent." / "Interpretação pronta. Um novo envio exige nova autorização." once. Focus stays on the button and the field is empty |
| 12 | Read the result | Reporting, possible impact and cited evidence are separate from the source reporting |
| 13 | At step 5, open the Culture story about the river archive | A disputed entry, an open question and a confirmed entry can be told apart. Each cited source can be expanded |
| 14 | In Settings, save with no change | "Settings saved." / "Configurações salvas." Focus stays on the save button |
| 15 | Open Private context & analysis, save an invented context, then remove it | "Analysis settings saved." and "Key and saved context removed. Local analysis restored." / "Configurações de análise salvas." and "Chave e contexto salvo removidos. Análise local restaurada." |
| 16 | On Route 24, type a context, then sign out from the rail and reopen the story | No private context, result or hidden field is read. The other reader keeps its own reading place |

Rows 14 and 15 use messages that appear together with their status region.
Listen for them specifically, because the browser tests cannot show that
Narrator announces them.

### Visual settings

In Edge at `http://127.0.0.1:4187` and in the Windows app, repeat rows 1, 3, 8
and 9 with a Windows contrast theme and then with Windows text size at 200%.
Check 400% browser zoom in Edge and record it apart from the automated 320 px
result. Restore your settings afterwards.

## Reproduce

Use a disposable database.

```powershell
npm.cmd run test:browser --prefix frontend
npm.cmd run test:tour --prefix tests -- --local-db --skip-build
npm.cmd run test:tour --prefix tests -- --local-db --skip-build --pt-BR
npm.cmd test --prefix tests -- --local-db --skip-build --desktop
```

Keep the guided tour and Windows runner separate so they can use their
disposable ports and profiles. See
[the Windows reader check](../tests/README.md#windows-application). Record only
synthetic announcements and version information in issue reports, and link any
defect found before marking the manual verification complete.
