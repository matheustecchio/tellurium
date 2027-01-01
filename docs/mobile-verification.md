# Mobile installation and update verification

The mobile release gate is [#22](https://github.com/matheustecchio/tellurium/issues/22).
Use a private secure origin, as described under [Phone sessions](#phone-sessions).
Use synthetic accounts,
fixture stories and the deterministic provider on both releases. Record only
device test metadata and screenshots with synthetic content.

| Environment | Result | Coverage |
| --- | --- | --- |
| Chromium for Testing with a 390 px touch viewport | Pass | Two tabs, two shell versions, explicit update, retained reader state, offline API boundary, sign-out and site-data eviction |
| Chromium for Testing, mobile checks in `frontend/e2e/mobile.spec.ts` | Pass | Rotation, 200% root text, device dark mode, EN and pt-BR, mobile menu and language focus, Back, private data after offline use and sign-out |
| Physical Android, Chrome and TalkBack | Blocked | Connect a test device to verify install, masked icon, standalone navigation, offline eviction and speech |
| Physical iPhone, Safari and VoiceOver | Blocked | Connect a test device to verify Home Screen install, display modes, safe areas, storage partitioning and speech |

No mobile device was attached to the verification workstation. For a device
run, record device type, OS, browser version, viewport width, text size,
theme, voice, install method and whether Safari or Chrome and the installed
app share a session. Attach focused failures to #22 and include the exact
release or service-worker cache identifier.

## Automated update rehearsal

The service worker installs a content-versioned shell and waits for the reader
to open the updated edition. Other open windows receive an update control
without navigating. The requested window opens the front page so activation
can complete without acknowledging a story. Cached lookups use the active
shell version. API requests stay outside the service worker cache.

```sh
npm run build --prefix frontend
npm run test:browser --prefix frontend -- --grep 'two windows|installable offline'
```

The test serves the production worker and assets on an ephemeral loopback
origin with two fixture editions. It exercises update activation with two
tabs, release-specific precached assets, the unchanged number of reads,
no offline API entries, sign-out and a clean start after clearing test site
data. Repeat the physical matrix before recommending phone installation.

### Recorded run

31 December 2026, Windows 11, Node 24.24.0, Playwright 1.66.1, on the adaptive
workspace (commit `5d25ddb`) with the menu fix described below.

| Command | Result |
| --- | --- |
| The rehearsal above, before the fix (shell `tellurium-shell-2884bba128a7bfdc7bf2`) | 2 passed |
| `npm run test:browser --prefix frontend -- --workers=2`, before the fix | 25 passed |
| The same command with the fix and `mobile.spec.ts` (shell `tellurium-shell-11174607342b8f23caa4`) | 30 passed |
| `node --test tests/private-pwa.test.mjs` | 4 passed |
| `node --test tests/phone-origin.test.mjs` | 2 passed |

At 200% text the toolbar grew to 92 px while the mobile menu stayed 54 px from
the top, covering part of the toolbar and its close button. The menu now starts
below the measured toolbar.

Chromium does not prove OS installation, the icon mask, safe areas, on-screen
keyboards, screen readers or eviction by the OS. The Compose private rehearsal,
the PostgreSQL integration suite, the timetable tour and the Windows desktop
check were not run because this workstation has no Docker or PostgreSQL.

Known behaviour to record on devices, unchanged by this run:

- The mobile menu closes with its button, Escape, a destination or Back. A tap
  outside it does nothing, and Back also leaves the current page.
- At 200% text the closed state of the longest select options can be cut off.
  The opened picker shows the full text.
- The offline shell uses the language last chosen while signed out. It does not
  store the account language, so a pt-BR account can see the notice in English.
- The language selector uses 13 px text. iOS Safari may zoom the page when it
  takes focus.

## Phone sessions

One person can run both. Use a build that includes the final icon from
[#13](https://github.com/matheustecchio/tellurium/issues/13); an older build
cannot pass the icon check. Use only fixture stories, the deterministic provider
and a throwaway account: name `Test Reader`, email `reader@example.invalid` and
a password used nowhere else.

Steps marked **[approval]** install software, change the computer or a phone's
trust, or open a network listener. Get the maintainer's go-ahead first. No
tunnel, public host or router change is needed or allowed.

### Start the private reader (both sessions)

1. **[approval]** Provide PostgreSQL 18 tools. The portable binaries are enough;
   no service or database setup is needed. Rust stable and Node 24 are also
   required. A computer with Docker can instead use the
   [Compose steps](operations.md#dedicated-compose-installation-and-smoke), which
   serve the reader on 4187 but do not provide the timetable steps below.
2. From the repository root in a PowerShell that is not elevated, check
   `git status`, then run:

   ```powershell
   npm.cmd ci --prefix contracts
   npm.cmd ci --prefix frontend
   npm.cmd ci --prefix tests
   Push-Location tests
   npm.cmd exec playwright -- install chromium
   $env:PG_BIN = 'C:\path\to\pgsql\bin'
   npm.cmd run tour -- --local-db
   ```

3. A Chromium window opens on the computer. Press Enter in the terminal **once**,
   until it says two publishers confirm 08:15. Leave it waiting. The reader is
   now at `http://127.0.0.1:4187`, on this computer only.
4. In a second terminal, record the build identifier:

   ```powershell
   curl.exe -s http://127.0.0.1:4187/sw.js | Select-String 'tellurium-shell-'
   ```

The `tests/run.mjs` runner owns this database and removes it when the tour ends.
This tour path has not been run on the recorded workstation.

### Android: connect over USB

No certificate and no network listener are needed, because Chrome treats
`localhost` as a secure context.

1. **[approval]** On the phone, enable Developer options and **USB debugging**,
   connect the cable and accept the computer's prompt.
2. On the computer:

   ```powershell
   adb devices
   adb reverse tcp:4187 tcp:4187
   ```

3. Open `http://localhost:4187` in Chrome on the phone.

Chrome may add a shortcut instead of a full app for a `localhost` origin.
Record which one you got. Installation may send the public manifest and icons
to Google's packaging service.

### iPhone: trusted HTTPS on a network you control

`adb reverse` has no iPhone equivalent, and a service worker requires HTTPS for
any address other than the device itself. Use a home network or the iPhone's
Personal Hotspot, never an office or public network. On a company computer,
check that the firewall and certificate steps are allowed.

1. Join both devices to that network. Note the computer's address there
   (`ipconfig`) and the iPhone's address (Wi-Fi details, or the computer's
   address list of the hotspot).
2. In Git Bash, make a certificate authority that lasts seven days, one server
   certificate, and delete the authority's private key at once:

   ```sh
   IP=192.168.1.20   # the computer's address
   tls=$(mktemp -d) && echo "$tls"
   (
     cd "$tls" && export MSYS_NO_PATHCONV=1 &&
     openssl req -x509 -newkey rsa:2048 -nodes -sha256 -days 7 \
       -subj "/CN=Tellurium phone test CA" \
       -addext "basicConstraints=critical,CA:TRUE,pathlen:0" \
       -addext "keyUsage=critical,keyCertSign" -keyout ca.key -out ca.crt &&
     openssl req -newkey rsa:2048 -nodes -subj "/CN=Tellurium phone test" \
       -keyout leaf.key -out leaf.csr &&
     printf 'subjectAltName=IP:%s\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n' "$IP" > leaf.ext &&
     openssl x509 -req -sha256 -days 7 -in leaf.csr -CA ca.crt -CAkey ca.key \
       -CAcreateserial -extfile leaf.ext -out leaf.crt &&
     rm ca.key
   )
   ```

3. **[approval]** In an administrator PowerShell, allow only this phone:

   ```powershell
   New-NetFirewallRule -DisplayName 'Tellurium phone check' -Direction Inbound `
     -Action Allow -Protocol TCP -LocalPort 8443 -LocalAddress 192.168.1.20 `
     -RemoteAddress 192.168.1.30 -Program (Get-Command node).Source
   ```

4. **[approval]** In Git Bash at the repository root, start the HTTPS front and
   leave it running:

   ```sh
   node tests/phone-origin.mjs "$IP" "$tls/leaf.crt" "$tls/leaf.key"
   ```

5. **[approval]** Send only `ca.crt` to the iPhone (for example by mail to
   yourself). Open it, then install it under **Settings > Profile Downloaded**.
   Enable it under **Settings > General > About > Certificate Trust Settings**.
6. Open `https://192.168.1.20:8443` in Safari. A certificate warning means the
   setup is wrong; do not continue past it.

The certificate chain, the HTTPS front, the service worker and the update were
checked on loopback only. The firewall rule, iOS trust and hotspot routing have
not been tried.

### Checks

Run them in order, once per phone. For each, write Pass, Fail or Not possible in
the result table. For a failure also write the steps, what you expected and what
happened, and take a screenshot.

Write down first: phone model, OS version, browser version, viewport width
(portrait and landscape, if known), text size, theme, build identifier and date.

| # | Android (Chrome, TalkBack) | iPhone (Safari, VoiceOver) |
| --- | --- | --- |
| 1 | Open the origin. Menu > **Add to Home screen** > **Install**. Note app or shortcut. | Share > **Add to Home Screen** with **Open as Web App** on. |
| 2 | Icon is legible inside the launcher mask, nothing cut off. | Icon is legible on the Home Screen, nothing cut off. |
| 3 | Launch from the icon. It opens without browser bars, and the top and bottom are not hidden by system areas. | The same, also clear of the notch and home indicator. |
| 4 | As a guest choose PT-BR in the top selector, then EN again, then PT-BR. All labels follow. | The same. The page does not stay zoomed after using the selector. |
| 5 | Sign up with the throwaway account using the on-screen keyboard. The focused field and the button stay reachable. Set the account language to PT-BR. | The same. |
| 6 | Open the menu. Every item is reachable. Close it with its button. | The same. |
| 7 | Open the Route 24 story. It says the reading was saved. Save the story. Open a source and its link, then return. | The same. |
| 8 | System Back from a story returns to the list. With the menu open, Back goes to the previous page and closes the menu. | Edge swipe Back in Safari. In the installed app, note how you get back. |
| 9 | Rotate on the story and on the list, with the menu closed and open. No sideways scroll or clipped control. | The same. |
| 10 | Set system font size and display size to largest, and Chrome's text size to 200%. Repeat 6 and 7. Restore. | Set Safari page zoom to 200% and iOS text size to largest. Repeat 6 and 7 in both surfaces. Note which settings apply. Restore. |
| 11 | Switch the phone to dark mode with the app theme on System. All text is readable. | The same. |
| 12 | Turn on TalkBack. Swipe through the list, menu and a story. Names, headings and state are spoken, the order makes sense and you can always move on. | The same with VoiceOver. |
| 13 | With TalkBack, change language, open the story, remove and add the saved story, find it under Saved. Turn TalkBack off. | The same with VoiceOver. |
| 14 | Open the installed app and a Chrome tab. Note whether both are signed in. | Open the installed app and Safari. Note whether they share the sign-in (they are not expected to). |
| 15 | Run the update check below. | Run the update check below. |
| 16 | Turn on airplane mode, then run `adb reverse --remove tcp:4187` (USB still works in airplane mode). Close the app fully and launch it. A connection notice appears, with no story, history, name or typed text. | Turn on airplane mode with Wi-Fi off. Close the app fully and launch it. The same result. |
| 17 | Run `adb reverse tcp:4187 tcp:4187`, leave airplane mode, tap Try again. The reader returns. Sign out, repeat 16 and restore. Nothing personal appears. | Leave airplane mode, rejoin the network and repeat the same steps. |
| 18 | On the computer open `chrome://inspect`, inspect the signed-out page and check Application > Cache Storage: no `/api/` entry and no personal text. | Needs a Mac with Web Inspector. Otherwise write Not possible. |
| 19 | Uninstall the app and delete Chrome's site data for `localhost:4187`. Reopen the origin online: fresh shell, guest session. | Delete the Home Screen icon and the address under **Settings > Apps > Safari > Advanced > Website Data**. Reopen: the same. |

#### Update check (check 15)

1. Sign in on both surfaces. Open the Route 24 story in the installed app and
   leave it on screen. Leave the browser tab on the front page, never on the
   story: reloading a story marks it as read. Note the History time and that
   the story is saved.
2. Press Enter **once** in the tour terminal (the 19:05 change). Do not open the
   story again on the phone.
3. Publish the second build from the repository root in PowerShell. It only
   thickens the line under the top bar:

   ```powershell
   Copy-Item frontend\src\workspace.css $env:TEMP\tellurium-workspace.css
   Add-Content frontend\src\workspace.css '.app-toolbar { border-bottom: 4px solid var(--accent); }'
   npm.cmd run build --prefix frontend
   ```

4. Record the new build identifier with the command from the start. It must
   differ.
5. In the browser tab, reload. It shows the thick line and **Open updated
   edition**. Switch to the installed app: note whether the same button appears
   without a restart. If it does not, close and relaunch, and record that.
6. Tap the button in one surface. It opens the front page with the thick line.
   The other surface stays on its page until you act.
7. Pass when the Route 24 change is still listed under **What changed**, History
   shows the same time, and the story is still saved exactly once.
8. Put the file back and rebuild:

   ```powershell
   Copy-Item $env:TEMP\tellurium-workspace.css frontend\src\workspace.css
   npm.cmd run build --prefix frontend
   ```

On iPhone the two surfaces may keep separate service workers. Update each and
record the difference.

### Cleanup

1. Press Enter in the tour terminal until it ends. This stops the services and
   removes the temporary database.
2. Android: `adb reverse --remove-all`, then turn off USB debugging.
3. iPhone: stop the HTTPS front, run
   `Remove-NetFirewallRule -DisplayName 'Tellurium phone check'` as
   administrator, remove the profile under **Settings > General > VPN & Device
   Management**, and delete the `$tls` folder and the mail with `ca.crt`.
4. Remove the app icon and site data from the phone. Run `git status` and confirm
   `workspace.css` has no leftover second-build line.

### Result table

Attach this to #22 with anonymized device details and synthetic-only
screenshots. Leave the matrix rows above Blocked until a real device run fills it.

| | Android | iPhone |
| --- | --- | --- |
| Device model | | |
| OS / browser version | | |
| Viewport, portrait / landscape | | |
| Install method and storage mode | | |
| Build identifiers, first / second | | |
| Date | | |
| 1 Install | | |
| 2 Masked icon | | |
| 3 Standalone and safe areas | | |
| 4 Language selector | | |
| 5 Keyboard sign-up | | |
| 6 Mobile menu | | |
| 7 Read, save, sources | | |
| 8 System back | | |
| 9 Rotation | | |
| 10 Enlarged text | | |
| 11 Dark mode | | |
| 12 Screen-reader traversal | | |
| 13 Reading and saving by speech | | |
| 14 Shared session | | |
| 15 Update | | |
| 16 Offline launch | | |
| 17 Offline after sign-out | | |
| 18 Cache inspection | | |
| 19 Eviction | | |
