# Desktop distribution rehearsal

[Issue #23](https://github.com/matheustecchio/tellurium/issues/23) tracks
external desktop distribution. The current rehearsal uses unsigned fixture
installers on a disposable GitHub-hosted Windows x64 runner. The reader uses
the same web build, local WebView2 and restricted API transport. One private
Axum API and worker supply the synthetic edition. This is a package test.

| Target | Installer | Current status |
| --- | --- | --- |
| Windows x64 with WebView2 | NSIS current-user | Rehearsal target. Approved-signer and public distribution checks are pending. |
| Windows ARM64 | Candidate NSIS | Unsupported for this release. |
| macOS | App and notarized distribution | Unsupported for this release. |
| Linux | Package format to be selected | Unsupported for this release. |

The local executable uses a numeric loopback HTTP origin for fixtures. For
private hosted access, the operator supplies one HTTPS origin in
`TELLURIUM_API_ORIGIN`. The app uses the Windows trust store and a fixed
allowlist of REST paths. The server and worker run independently. See
[desktop setup](../desktop/README.md) and [private release operations](private-release.md).

## Disposable Windows verification

The usual CI builds the current NSIS package. Dispatch the verification
workflow on the release candidate branch to add the install rehearsal.

```sh
gh workflow run verify.yml --ref <verified-candidate-branch>
```

The step requires a GitHub-hosted x64 Windows runner with WebView2. It builds
the candidate with an isolated patch-version override and checks each SHA256
digest. It rejects the candidate with the baseline digest as a negative
control. The runner installs the baseline for its current user, upgrades in
the same directory and checks the application, registry entry, Start menu
target and absence of bundled server binaries. The installed candidate starts
against a guest-only fixture on loopback. The step checks the session request
and then uninstalls the fixture and verifies removal.

The [local Windows reader check](../tests/README.md#windows-application)
exercises the release executable with Axum and PostgreSQL. It verifies login,
reading history, saved state, language, keyboard consent, citation permissions
and a guest session after a process restart. The first hosted installer
run verified both installs and removal, and could not attach the WebView2 test
debugger. The installed startup check exercises the transport directly. Keep
the full interactive test on the clean signed-package checklist.

Record runner OS, architecture, WebView2 version, commit, Rust and Node
versions, the baseline and candidate versions and digests, and the workflow
run. Keep failure output sanitized. Follow the published Tauri prerequisites
when reproducing with a dedicated Windows VM. [Tauri Windows installer guidance](https://v2.tauri.app/distribute/windows-installer/) · [GitHub runner environment variables](https://docs.github.com/en/actions/reference/workflows-and-actions/variables)

## Distribution approval

External distribution is not approved. Nothing below is chosen, bought or
created: there is no publisher identity, code-signing certificate, timestamp
policy, updater key or update origin. The maintainer records each decision here
or on [#23](https://github.com/matheustecchio/tellurium/issues/23) before the
signed rehearsal. Package signing and the update channel are approved
separately, so a signed installer can be rehearsed or shared while updates stay
disabled. The icon direction in
[#13](https://github.com/matheustecchio/tellurium/issues/13) also needs
approval. Acquiring certificates, enrolling in services and publishing binaries
each need their own approval.

## Two signing keys

Windows code signing and the desktop updater use unrelated keys. Neither exists
yet, and one never substitutes for the other.

| | Authenticode certificate | Updater signing key |
| --- | --- | --- |
| Signs | Installer, application and uninstaller | The finished installer, after Authenticode signing, into a `.sig` file |
| Checked by | Windows, SmartScreen and `verify-release.ps1` | The installed application, before it runs an update |
| Public part | Certificate issued by a public certificate authority | Compiled into the build as `TELLURIUM_UPDATER_PUBLIC_KEY` |
| Private part held by | Hardware token, cloud HSM or signing service, controlled by the publisher | Proposed: the maintainer, as a password-protected file with two offline copies |
| If lost | Signing stops until the certificate is reissued. Already timestamped releases keep verifying. A new identity starts its own SmartScreen reputation. | Installed builds can accept no further update. Ship a new build with a new public key that users install by hand. |
| If leaked or misused | Stop signing and ask the issuer to revoke. Withdraw affected release records and downloads. | Remove the update manifest, create a new key, ship a new build by hand. Installed builds trust the old key until they are replaced. |

The updater checks its own signature and the signed version. It does not check
Authenticode. Whoever holds the updater private key and can also change what the
update origin serves can run code on every installed reader with updates, with
or without the certificate.
[Tauri updater signing](https://v2.tauri.app/plugin/updater/#signing-updates) ·
[Authenticode timestamps](https://learn.microsoft.com/en-us/windows/win32/seccrypto/time-stamping-authenticode-signatures)

## Decisions for the maintainer

Sources were reviewed on 2026-12-31. Check terms, eligibility and prices on the
linked pages again before committing to anything.

1. **Publisher identity.** Recommendation: the person or legal entity that will
   answer for support and incidents, recorded here as `<PUBLISHER>`. An
   organization keeps a personal name off the package but needs legal entity
   validation. An individual is simpler to set up but shows a personal legal
   name to everyone who installs. The certificate carries the validated name,
   not a chosen product or brand name.
   [Artifact Signing FAQ](https://learn.microsoft.com/en-us/azure/artifact-signing/faq)
2. **Certificate type and key location.** Recommendation: Azure Artifact Signing
   with a Public Trust profile if the publisher is eligible; otherwise an OV
   certificate from a public authority with the key in its cloud HSM or hardware
   token. Never keep an exportable key file in the repository or as a CI secret.
   - Artifact Signing keeps the key in Microsoft's service. Microsoft lists it at
     about 9.99 USD a month. Eligibility depends on country and on whether the
     publisher is an organization or an individual, and Microsoft's own pages
     list different country sets, so confirm it in the
     [quickstart](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart).
     Its certificates renew daily, so the thumbprint differs between releases.
     The durable identity is the profile EKU.
     [Certificate management](https://learn.microsoft.com/en-us/azure/artifact-signing/concept-certificate-management)
   - OV is available more widely, listed by Microsoft at 150 to 300 USD a year.
     The key must be in hardware, a token complicates automated builds, and
     certificates issued from March 2026 last at most 460 days.
     [CA/Browser Forum requirements](https://cabforum.org/working-groups/code-signing/requirements/)
   - Use the identity only in the approved release process. A workflow that signs
     or holds a signing secret is a separate reviewed change.
   - EV costs more and no longer skips SmartScreen warnings. A self-signed
     certificate is unsuitable for distribution.

   [Microsoft signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
3. **Timestamp service.** Recommendation: the RFC 3161 service of the chosen
   provider with SHA-256, and no release without a timestamp. For Artifact
   Signing that is `http://timestamp.acs.microsoft.com`. Without a timestamp the
   signature stops verifying when the certificate expires. The cost of this
   choice is that signing needs the service to be reachable.
   [Artifact Signing integrations](https://learn.microsoft.com/en-us/azure/artifact-signing/how-to-signing-integrations) ·
   [SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool)
4. **Audience.** Recommendation: a small invited private trial on Windows x64,
   within the limits in [private release operations](private-release.md). A new
   signed package can still show a SmartScreen warning while reputation builds,
   so testers need to know the expected publisher name. Public downloads widen
   the support burden. The Microsoft Store avoids the warning only for MSIX,
   which this project does not build. Every tester also needs an approved HTTPS
   API origin in `TELLURIUM_API_ORIGIN`.
   [SmartScreen reputation](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)
5. **Update origin and key.** Recommendation: a static HTTPS host on a domain the
   publisher controls, and an updater key created by the maintainer on a trusted
   machine. Keep the channel disabled in distributed builds until the signed
   rehearsal passes. The manifest and installer must share one origin and be
   served directly: the updater refuses redirects, custom ports, credentials and
   query strings, so the files must be readable without a login. GitHub release
   download links redirect and therefore do not work with this updater. A
   dedicated host adds a service and a domain to protect.
   [Tauri updater](https://v2.tauri.app/plugin/updater/) ·
   [GitHub release links](https://docs.github.com/en/repositories/releasing-projects-on-github/linking-to-releases)

## Release matrix

| Package | Signature | Evidence so far |
| --- | --- | --- |
| Windows x64 NSIS 0.1.0 and 0.1.1 fixtures | Unsigned | Install, upgrade, installed guest session request and removal on a [disposable hosted runner](https://github.com/matheustecchio/tellurium/actions/runs/52113911984) |
| Windows x64 release executable, not installed | Unsigned | Local reader journey with Axum and PostgreSQL, including restart |
| Windows x64 signed NSIS | None exists | Not tested |
| Windows ARM64, macOS, Linux | None built | Unsupported for this release |

Still missing for a signed x64 release:

- Signature, signer, timestamp and digest verification in a clean environment,
  including a rejected mismatch
- Signed clean install, in-app upgrade, interrupted update, rollback and removal
- Login, history, locale, analysis consent, approved source opening, keyboard
  use and session clearance on restart in the installed signed package
- Settings, local reader data and publisher registry across the upgrade
- Launcher and taskbar icon at more than one display scale
- Behavior on a machine without WebView2. The installer's default is to download
  the runtime, and the hosted runner already had it.
- A check that build output and logs of a signing run contain no secret

## Verify a release

For each signed installer the maintainer writes a release record outside the
build output and has it reviewed. Take the values from the signing run, not from
the copy being checked, and deliver the record separately from the download.

```json
{
  "file": "Tellurium_0.1.0_x64-setup.exe",
  "version": "0.1.0",
  "sourceRevision": "<40-character commit>",
  "buildRun": "<build run or build log reference>",
  "sha256": "<64 hexadecimal characters>",
  "signerThumbprint": "<40 hexadecimal characters>"
}
```

Before approving a record, confirm that the thumbprint belongs to the approved
publisher. With Artifact Signing, check the certificate subject and the profile
EKU (`1.3.6.1.4.1.311.97.*`) because the thumbprint changes. Then, in Windows
PowerShell:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\verify-release.ps1 -Installer <installer> -Record <record.json>
```

Exit code 0 means the file name, SHA256, embedded Authenticode signature, signer
and timestamp all match. Anything else blocks installation. The script reads the
file and never installs or runs it. `version`, `sourceRevision` and `buildRun`
are required provenance and are not compared with the file contents. The script
does not check certificate revocation, so withdraw the record and the download
when a certificate is revoked. Its offline tests run with
`npm run test:release --prefix tests` on Windows.
[Get-AuthenticodeSignature](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.security/get-authenticodesignature)

## Signed rehearsal

Run this once the five decisions are recorded. Use a build machine with the
approved signing access, a disposable Windows 11 x64 VM with a clean snapshot,
and a private fixture server with synthetic data. To reach a
[Compose server](operations.md) on another machine as loopback, run
`ssh -N -L 4173:127.0.0.1:4173 <user>@<server>` in the VM and use
`http://127.0.0.1:4173` as the API origin. Angle brackets mark values to fill in.
Keep key material, passwords and the signing configuration outside the checkout.

1. **Prepare.** Record the commit, Rust, Node and Tauri CLI versions. Write
   `<signing.json>` with the `bundle.windows` settings for the chosen provider:
   `signCommand`, or `certificateThumbprint`, `digestAlgorithm` (`sha256`),
   `timestampUrl` and `tsp` (`true`). Signing inside the Tauri build covers the
   application and uninstaller as well as the installer.
   [Tauri Windows signing](https://v2.tauri.app/distribute/sign/windows/)
2. **Build the baseline and candidate** from the same commit, with a rehearsal
   manifest URL that no distributed build uses:

   ```powershell
   $env:TELLURIUM_UPDATER_MANIFEST = 'https://<update-host>/rehearsal/latest.json'
   $env:TELLURIUM_UPDATER_PUBLIC_KEY = (Get-Content -Raw <updater.key.pub>).Trim()
   Set-Location desktop
   npm.cmd ci
   npm.cmd run tauri -- build --config <signing.json> --bundles nsis -- --locked
   npm.cmd run tauri -- build --config <signing.json> --config <candidate-version.json> --bundles nsis -- --locked
   ```

   `<candidate-version.json>` contains only the next patch version, for example
   `{ "version": "0.1.1" }`.
3. **Sign the update and write records.** Enter the updater key password at the
   prompt.

   ```powershell
   npm.cmd run tauri -- signer sign --private-key-path <updater.key> --app-version <candidate-version> <candidate-installer>
   Get-FileHash -Algorithm SHA256 <installer>
   (Get-AuthenticodeSignature <installer>).SignerCertificate.Thumbprint
   ```

   Write and review one record per installer. Publish the candidate and this
   `latest.json` later, in step 7:

   ```json
   {
     "version": "<candidate-version>",
     "notes": "Signed rehearsal.",
     "platforms": {
       "windows-x86_64": {
         "url": "https://<update-host>/rehearsal/<candidate-file>",
         "signature": "<contents of the .sig file>"
       }
     }
   }
   ```

4. **Verify in the clean VM.** Download the installers through a browser and
   note any SmartScreen text. Run `verify-release.ps1` on both. Then confirm that
   it rejects the candidate against the baseline record, and rejects a copy with
   one byte appended. Record whether WebView2 was already present.
5. **Clean install** the verified baseline. Confirm a current-user install, one
   Start menu shortcut, no server executable, `Valid` signatures with the
   approved signer on `tellurium-desktop.exe` and `uninstall.exe`, and the
   launcher and taskbar icon at 100% and 150% scale.
6. **Use the reader.** Set the origin for the user with
   `[Environment]::SetEnvironmentVariable('TELLURIUM_API_ORIGIN', '<origin>', 'User')`
   and sign out of Windows and back in. Check login, history, locale, explicit
   analysis consent, an approved source link, a refused unapproved link and
   keyboard use. Change appearance and language, save a story, follow a topic,
   enable the startup update check and note the publisher registry entries.
   Restart the app: the session is cleared and device settings remain. Snapshot
   the VM.
7. **Interrupt the update.** Publish the manifest and candidate. After each case
   confirm which version starts, then check for updates again.
   - Cancel during the download.
   - Disconnect the VM network during the download. Throttle the VM network if
     the download is too quick to interrupt.
   - Serve an installer with one byte appended. The app must report that the
     package could not be verified and run nothing. Restore the good file.
   - End the installer process during installation, then recover by running the
     verified candidate installer. Restore the snapshot afterwards.
8. **Upgrade** from the baseline with the in-app button. Confirm the new version,
   the signatures from step 5, device settings, history, saved stories, followed
   topics and the publisher registry.
9. **Roll back.** The updater only offers newer versions, so this is manual.
   First pass the compatibility check under [rollback](#rollback). Verify the
   baseline against its record, run it over the candidate, and record what the
   installer asks, the resulting version and whether settings and data remain.
10. **Remove** through Windows Settings. Confirm that the executable,
    registration and shortcut are gone and the server still works. Record the
    choice offered for app data and what remains under
    `%LOCALAPPDATA%\app.tellurium.reader`.
11. **Close.** Remove the rehearsal manifest, clear the two `TELLURIUM_UPDATER_*`
    variables, search build and test logs for secrets, and attach the sanitized
    table to #23.

### Rehearsal results

| Field | Value |
| --- | --- |
| Date and operator role | |
| Commit, Rust, Node, Tauri CLI | |
| VM OS build, architecture, WebView2 | |
| Publisher, signer identity, timestamp service | |
| Baseline version and SHA256 | |
| Candidate version and SHA256 | |

| Step | Expected | Result (pass, fail, not run) | Notes |
| --- | --- | --- | --- |
| 4. Verification | Both accepted; both negative controls rejected | | |
| 5. Clean install | Current user, signed files, shortcut, icons | | |
| 6. Reader journey | All checks pass; session cleared on restart | | |
| 7a. Cancel | Baseline keeps running | | |
| 7b. Network loss | Failure shown; baseline keeps running | | |
| 7c. Altered package | Refused as unverified | | |
| 7d. Killed installer | State recorded; verified installer recovers | | |
| 8. Upgrade | Candidate runs with settings and data | | |
| 9. Rollback | Baseline runs against the current API | | |
| 10. Removal | Application removed; leftover data recorded | | |
| 11. Secrets | None in build output or logs | | |

## Rollback

Keep the previous verified package and its release record. Verify the previous
binary against the current private API and its forward-migrated schema before
reinstalling. If that compatibility test fails, pause rollout and use the
[quarantined recovery procedure](recovery.md). Removing or reverting the update
manifest stops further upgrades and does not downgrade installed readers.
