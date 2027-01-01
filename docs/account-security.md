# Account security and recovery

## Registration policy

`ACCOUNT_REGISTRATION=local` keeps the fixture edition usable. It creates a local password account immediately. That account has no verified recovery contact. Use only invented addresses in this mode. `closed` refuses new registrations while existing accounts can sign in. `verified` sends a code and creates the reader only when its recipient provides the code and chooses a password. It requires `SESSION_SECURE=true` and a configured disposable loopback mailbox. In verified mode, unverified local accounts and their sessions cannot sign in. Decide how to handle any existing local accounts before enabling it. An operator must review contact ownership outside this fixture workflow.

The code is copied into the app. It appears in no link, redirect or referrer. Codes are random, purpose-bound and expire after 15 minutes. A valid code is consumed atomically with its account change. Recent pending requests for the same address and purpose are coalesced. An address already in use gets the same accepted registration response in verified mode. The recovery endpoint gives the same response for all valid addresses and only delivers to verified accounts. Use a generic success message and a bounded response delay. These controls follow the [OWASP password recovery guidance](https://cheatsheetseries.owasp.org/cheatsheets/Forgot_Password_Cheat_Sheet.html).

`ACCOUNT_MAIL_SINK_PORT` allows delivery only to `http://127.0.0.1:<port>/mail` in the API process network namespace. The JSON input has recipient, purpose, locale and code. Use the in-memory rehearsal sink with a disposable database. Do not expose the port, capture requests or forward this adapter to real mail. Clear the mailbox at test shutdown. The local adapter is a fixture seam. A public installation requires a separately reviewed delivery service and abuse controls before enabling verified registration.

## Credential changes and reader data

Account security lists creation and expiry dates and marks the current session. Session identifiers are kept on the server. Enter the current password for each password change, revocation of other sessions, export or deletion. A password change rotates the current session and revokes other sessions. Recovery revokes every session and requires a fresh login. An in-flight login authorized with the old password cannot create a session after the password changes.

Export displays private account data in the authenticated page for the reader to copy. It includes preferences, follows, bookmarks, reads and session dates. Hashes and contact codes are excluded. The app does not cache export responses. Deletion requires the current password and typing `DELETE`. It removes the account, sessions, contact challenges and private reading state from the active database. Shared stories and source records remain.

Keep backups private and expire them according to the agreed [recovery retention](recovery.md). Record a deletion outside the backup using the minimum account identifier necessary to reapply it during any recovery before reopening access. An operator should resolve backup holds and any longer retention with the data owner. Retain no raw codes or private content in the deletion record. Expired challenges and hashed throttle buckets are removed on later account activity. For an idle installation, an operator can remove rows whose expiry is in the past. Restores clear sessions, codes and counters.

## Edge configuration

Terminate HTTPS at a controlled proxy and bind the app origin so clients cannot reach it directly. Enable secure cookies and protect the private proxy-to-API route. The web client uses a same-origin API and the application enforces its write header and same-site boundary. Keep request bodies bounded at the edge as well as the app. Turn off logging of request bodies, cookies, mail inputs and authentication headers. Only send coarse sanitized failure counts to monitoring.

Every replica consults the same PostgreSQL limits. The default admits up to 60 guarded requests per minute globally and 10 per identity and action per ten minutes. Short-lived hashed buckets have a fixed maximum count. An independent per-process limit caps concurrent Argon2id work. Client-supplied forwarding headers never affect the application limits. If the edge needs per-network throttling, configure it to overwrite inbound forwarding headers and limit only the actual client address established by a trusted proxy. Tune these limits with measured traffic before offering public signup. See the [OWASP authentication guidance](https://cheatsheetseries.owasp.org/cheatsheets/Authentication_Cheat_Sheet.html).

## Rehearsal

Build the backend binaries and frontend, install Chromium and run `npm run test:accounts --prefix tests`. The rehearsal uses an isolated schema in a local integration database when `DATABASE_URL` is set, or starts a disposable cluster otherwise. It uses two API processes on loopback and keeps synthetic mail in memory. It checks keyboard flows in English and Brazilian Portuguese, expiry, replay, revoked sessions, reader isolation, export, erasure and shared limits. The existing outcome for local signup and ordinary reads remains covered by the independent HTTP and Chromium suite.
