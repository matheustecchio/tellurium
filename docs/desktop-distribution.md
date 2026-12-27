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

Obtain approval for the final icon direction in
[#13](https://github.com/matheustecchio/tellurium/issues/13), the Windows
publisher identity, the signing mechanism and the private distribution
audience. The maintainer records the approved certificate thumbprint and
timestamp policy. Protect the signing credential in the approved key store and
avoid recording certificate secrets in builds, logs or source control. Use
the selected identity only on the approved release workflow.

Record the signed installer checksum with its source revision and build run.
In a clean Windows environment, compare the SHA256 digest against the reviewed
release record and use `Get-AuthenticodeSignature` to verify that Windows
reports a valid signature, the signer matches the reviewed identity and the
signature has a trusted timestamp. A digest mismatch, missing signature,
unapproved signer or failed trust check blocks installation. Repeat the
install, update and removal on the signed artifacts and record the result.
Verify the launcher and taskbar icon in the approved package at more than one
scale. [Microsoft Authenticode signature check](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.security/get-authenticodesignature)

For rollback, keep the previous verified package and release digest. Verify
the previous binary against the current private API and its forward-migrated
schema before reinstalling. If that compatibility test fails, pause rollout
and use the [quarantined recovery procedure](recovery.md). Store enrollment,
certificate acquisition and publication require separate approval.
