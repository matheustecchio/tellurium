# Mobile installation and update verification

The mobile release gate is [#22](https://github.com/matheustecchio/tellurium/issues/22).
Use a private HTTPS origin that both devices can reach. Use synthetic accounts,
fixture stories and the deterministic provider on both releases. Record only
device test metadata and screenshots with synthetic content.

| Environment | Result | Coverage |
| --- | --- | --- |
| Chromium for Testing with a 390 px touch viewport | Pass | Two tabs, two shell versions, explicit update, retained reader state, offline API boundary, sign-out and site-data eviction |
| Physical Android, Chrome and TalkBack | Blocked | Connect a test device to verify install, masked icon, standalone navigation, offline eviction and speech |
| Physical iPhone, Safari and VoiceOver | Blocked | Connect a test device to verify Home Screen install, display modes, safe areas, storage partitioning and speech |

No mobile device was attached to the verification workstation. For a device
run, record device type, OS, browser version, viewport width, text size,
theme, voice, install method and whether Safari or Chrome and the installed
app share a session. Attach focused failures to #22 and include the exact
release or service-worker cache identifier.

## Device sequence

1. On Android, open the private origin in Chrome and use the install action
   in its menu. On iPhone, add the origin to the Home Screen from Safari and
   enable **Open as Web App** when offered. Check the icon and that the launch
   opens inside the installed edition. [Chrome installation guide](https://support.google.com/chrome/answer/9658361?co=GENIE.Platform%3DAndroid&hl=en-EN) · [Safari installation guide](https://support.apple.com/en-gb/guide/iphone/iphea86e5236/27/ios/27)
2. Read, save and open sources in both languages. Use system Back, portrait
   and landscape, dark mode and larger text. Check the icon inside the OS
   mask, standalone safe areas, the language selector, keyboard input,
   screen-reader traversal and signed-in status.
3. Keep the story open and start another window or browser surface on the
   same origin. Publish the second build to that private origin and record
   whether the two surfaces share the service-worker registration. Wait for
   the update control. Opening the updated edition should take only the
   requesting window to the front page. The other window should retain its
   reading position, and neither should submit a read or bookmark in the
   background.
4. Go offline and reload the installed shell. Check that the connection
   notice remains visible and the app has no private cached story, history,
   credentials or context. Reconnect and sign out. Remove site data only
   from the test origin and confirm that reconnecting installs a fresh shell
   and offers a guest session.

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
