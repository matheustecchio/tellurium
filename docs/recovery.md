# PostgreSQL backup and recovery

## Ownership and scope

The installation owner is the data owner. A designated database operator performs recovery, records aggregate results and obtains the owner's release decision. A separate key custodian controls the archive key. One person may fill these roles for a local fixture installation.

Proposed targets for a future small private installation are a recovery point within 24 hours, recovery within two hours of incident declaration and 30 days of encrypted daily recovery points. Confirm these with the owner, measure on representative data and align deletion with source permissions before scheduling anything. An expired or restricted source must stay out of service after recovery. Keep the archive key until all dependent backups expire. Review exceptions with the owner. This repository schedules nothing.

## Synthetic rehearsal

Use PostgreSQL 18, Node 24 or later and Rust stable. Run from the repository root as an ordinary user. Install PostgreSQL tools on PATH or set `PG_BIN` to the server tool directory. Set `PG_CLIENT_BIN` if `pg_dump` and `pg_restore` live elsewhere. The client tool directory defaults to the process environment's `PG_BIN`, then PATH. A root .env entry for PG_BIN is read only by the disposable server helper.

```sh
npm ci --prefix tests
cargo build --locked --bins --manifest-path backend/Cargo.toml
npm run test:recovery --prefix tests
```

The runner uses fresh synthetic accounts, a disposable PostgreSQL cluster on 127.0.0.1:55440 and isolated API processes on 127.0.0.1:18189. It ignores operator database settings, disables live feeds, and never starts the website or scheduled worker. It invokes only the fixture worker once. Archive files and the database cluster are temporary. Keep the ports free. The first-milestone seed is an explicitly invoked Rust test sharing the upgrade fixture. Never point it at another instance.

Afterward, run [the independent HTTP and browser suite](operations.md#native-integrated-checks) with `npm test --prefix tests -- --local-db`. It starts a separate fresh cluster and needs the frontend dependencies and Chromium. Do not attach backups, plaintext, logs, database URLs, keys or traces to CI or issues.

## Operator procedure

Use only with separate authorization. Run on a trusted local machine with no untrusted writers. The Node commands below use the dependencies in `tests/`. Keep shell tracing, process dumps, inherited debug settings and terminal recording off.

1. Choose an owner-only directory on encrypted storage outside the checkout. Use mode 0700 on Unix or an owner-only inherited ACL on Windows. The tool creates a new file exclusively with mode 0600 on Unix and rejects group or world file permissions there. Check Windows ACLs separately. Keep the storage volume and recovery key in separate protection domains.
2. Use a secret manager to inject `DATABASE_URL` and `TELLURIUM_BACKUP_KEY` into the operator process. Supply a PostgreSQL URI with the actual user, percent-encoded password, 127.0.0.1, explicit port and database name. No query options or fragments. Choose a lower-case database identifier beginning with a letter. Use a dedicated reader with access to all application tables and sequences. For Compose, use its published loopback database port. Use a separate random 32-byte archive key in standard base64. Never reuse the database password. Record only secret-manager version references outside the archive.
3. Choose a new filename. Run the following in the protected working environment, substituting a private path. The tools never overwrite a file. On failure quarantine any partial output and choose a new path.

```sh
node tests/backup.mjs create /private/edition.enc
node tests/backup.mjs verify /private/edition.enc
```

A single [PostgreSQL 18 custom dump](https://www.postgresql.org/docs/18/app-pgdump.html) takes a consistent snapshot. Session rows, outstanding contact codes, temporary account limits, ownership and ACL grants are excluded. The archive still contains sensitive account records, password hashes and reading history. No server key or login password is added. The command keeps plaintext in process memory, encrypts with AES-256-GCM using a fresh 12-byte nonce and authenticates a version header. It syncs the file and verifies readback. Verification requires only the archive key. Successful output contains the compressed plaintext byte count and elapsed milliseconds. Record encrypted file size separately. Budget several times the dump size in RAM. The local tool caps the dump at 256 MiB and each client process at five minutes. Reassess storage and tooling before exceeding these limits.

## Restore and validation

1. Only restore trusted archives from the expected owner. A PostgreSQL archive can execute SQL. Use a separate private PostgreSQL 18 cluster disconnected from ordinary traffic. Block egress and live intake, stop application writers and background services, and keep the original volume intact. Inject a new destination `DATABASE_URL` naming a **nonexistent** database beginning with `restore_`. Its operator needs CREATEDB and access to the maintenance database `postgres`. Keep the archive key available only for verification and restore.
2. Run `node tests/backup.mjs restore /private/edition.enc`. Authentication and archive listing precede database creation. Creation refuses even an empty existing database. Connections start disabled until PUBLIC access is revoked. The tool also places the destination in rights quarantine. [pg_restore](https://www.postgresql.org/docs/18/app-pgrestore.html) runs in one transaction. Restored sessions, pending contact codes and rate counters are deleted. On failure leave the target isolated for inspection and choose a fresh name. The command never drops a database.
3. Remove the archive key from the process environment. On the destination run `cargo run --locked --manifest-path backend/Cargo.toml --bin migrate` as the destination owner or use the packaged `migrate` executable. Plain `migrate` applies ordinary forward migrations without starting HTTP or intake. A pre-retirement archive retains its provider data with this command. Check the migration count and last completed intake against the expected recovery point. Inspect only aggregate results.

```sql
SELECT max(version) FROM _sqlx_migrations WHERE success;
SELECT count(*) FROM sessions;
SELECT count(*) AS completed, max(finished_at) AS last_success
FROM ingestion_runs WHERE status = 'success';
SELECT count(*) AS blocked FROM sources
WHERE enabled AND (review_status <> 'approved' OR NOT allow_storage OR NOT allow_display);
SELECT count(*) AS revisions FROM developments;
```

4. Keep rights quarantine enabled while checking the archive's recovery point and restoring the independent [source rights journal](sources.md#restriction-and-retirement). Current builds suppress all stories and intake in a quarantined database. Never serve a restored snapshot with binaries from before migration 0008. With a manual PostgreSQL restore, explicitly set `tellurium.rights_quarantine` to `on` at the database level before opening connections. Read the current journal from outside the backup. Replay applicable decisions with their original IDs. Repeat every required purge until the preview shows no affected records. Escalate an unavailable journal or unresolved rights decision and keep that target quarantined.

   Expect zero sessions and zero blocked sources. A first-milestone database has no intake history before its first worker cycle. Compare the restored registry against current rights, attribution, retention and AI permissions, including changes since the backup. Pause restricted sources and withhold affected reporting. Audit database ownership, schema access and role grants. Reapply the intended application role explicitly because ACLs are excluded. Never start the restored service with a privileged operator login.
   Once the reviewer confirms that the current rights and retirements are applied, disable quarantine **only on the new database**. In the maintenance database, an operator can run `ALTER DATABASE restore_example SET tellurium.rights_quarantine = 'off';` with the exact recovery target. Reconnect all clients to pick up the setting. Then confirm withdrawn and retired evidence is still unavailable. Keep the service private pending cutover.

5. Keep `ALLOW_LIVE_SOURCES=false` and `INGESTION_MODE=fixtures`. Archives and upgraded databases may hold encrypted provider keys and context saved by earlier versions. Restrict access to those archives and keep the original provider encryption key separate while recovery is authorized. Validate account isolation, publication precision, citations, revision cursors and duplicate replay on the synthetic copy. Never inject test fixtures into recovered user data.
6. Obtain approval for the recovery point and any lost writes. Freeze the original writers, make the final backup if available, verify the target and switch the application connection in the secret manager. Start only one API and worker pair after the access and policy checks. Require fresh login. If validation fails before writes resume, stop the new pair, revert the connection, invalidate old sessions on the selected database and restart the original binaries. After writes resume, freeze both sides and reconcile new writes before rollback. Never overwrite the original volume or run two writers against diverging copies.

## Recovering legacy analysis context

The reader export through migration 0018 included the reader's saved analysis
context when the original provider encryption keyring was available. For a
reader who still needs this context after an upgrade to 0019, use an authorized
pre-0019 archive that contains the requested context. Restore it to a new
private database in quarantine. Use the original release that matches the
archive through 0018, for example [the #71 merge](https://github.com/matheustecchio/tellurium/commit/743da3024540c3fe7e104706d197726dad0239b4).
Use that release's own migrator and the matching provider encryption keyring.

Keep this recovery environment isolated from ordinary traffic and model
providers. Keep rights quarantine enabled and the worker stopped. Give the
authorized reader local access only to the authenticated account export, using
a temporary local session and their account password. Transfer the context
through an approved private channel and retire the recovery environment under
the agreed retention policy. The export excludes the provider API key.

For archives already at 0019, the current reader's export omits the provider
context. A release through 0018 expects its own schema. If a reader still
needs an export and the compatible archive or keys are unavailable, preserve
the legacy rows and defer retirement until a recovery path is approved.

## Rehearsal record

On 2026-12-25 the local verification operator (Codex, synthetic environment only) used Windows x64, PostgreSQL server and clients 18.7, Node 26.13.0 and Rust 1.100.1. The encrypted archive measured 42,012 bytes. Creation took 484 ms, restore took 774 ms and the full rehearsal took 23,454 ms. These timings apply to the fixture dataset only.

Two readers retained separate follows, bookmarks, history and a revision 1 Route 24 cursor. Duplicate evidence left the timeline unchanged. The later correction advanced to revision 2 once, with its source. Checks included original timestamps, date-only precision, last successful intake, invalidated sessions, profile decryption and revocation, source preservation, truncated input, unavailable or incorrect keys, an occupied target and a separate migration 1 snapshot upgraded to migration 7. No real backup or cutover occurred.
