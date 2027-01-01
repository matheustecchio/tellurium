// This entry point always owns a disposable cluster. It never uses an operator database.
import { randomBytes, randomUUID } from 'node:crypto'
import { spawn, spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { setTimeout as delay } from 'node:timers/promises'
import pg from 'pg'
import { privatePostgres } from './private-postgres.mjs'

// A failed child operation never forwards SQL, account values or connection strings.
const root = fileURLToPath(new URL('../', import.meta.url))
const bin = (name) =>
  join(
    process.env.CARGO_TARGET_DIR || resolve(root, 'backend/target'),
    'debug',
    name + (process.platform === 'win32' ? '.exe' : ''),
  )
const secret = () => randomBytes(32).toString('base64')
const archiveKey = secret()
const start = Date.now()
let stage = 'initialization'
const check = (ok) => {
  if (!ok) throw Error()
}
const base = Object.fromEntries(
  Object.entries(process.env).filter(([k]) =>
    /^(path|home|userprofile|appdata|localappdata|systemroot|windir|comspec|pathext|temp|tmp|lang|cargo_target_dir|cargo_home|rustup_home|PG_BIN|PG_CLIENT_BIN)$/i.test(
      k,
    ),
  ),
)
const command = (program, args, env, status = 0) => {
  const result = spawnSync(program, args, {
    env: { ...base, ...env },
    cwd: root,
    windowsHide: true,
    timeout: 300000,
  })
  check(result.status === status)
  return result
}
let cluster
const uri = (db) => new URL('/' + db, cluster).href
const env = (db) => ({
  ...base,
  DATABASE_URL: uri(db),
  ALLOW_LIVE_SOURCES: 'false',
  INGESTION_MODE: 'fixtures',
  SESSION_SECURE: 'false',
  BIND_ADDR: '127.0.0.1:18189',
})
const exec = (db, name, ...args) => command(bin(name), args, env(db))
async function query(db, sql) {
  const c = new pg.Client({ connectionString: uri(db) })
  try {
    await c.connect()
    return (await c.query(sql)).rows
  } finally {
    await c.end()
  }
}
const scalar = async (db, sql) => Object.values((await query(db, sql))[0])[0]
const source = 'integration'
const target = 'restore_edition'
const route = 'stories/route-24'
const api = 'http://127.0.0.1:18189/api/v1/'
async function server(db, work) {
  const probe = createServer().listen(18189, '127.0.0.1')
  await once(probe, 'listening')
  await new Promise((resolve) => probe.close(resolve))
  const child = spawn(bin('api'), [], {
    env: env(db),
    stdio: 'ignore',
    windowsHide: true,
  })
  const exited = once(child, 'exit')
  let ready = false
  try {
    for (let i = 0; i < 100; i++) {
      check(child.pid && child.exitCode === null)
      try {
        if ((await fetch(api + 'health', { redirect: 'error', signal: AbortSignal.timeout(1000) })).ok) {
          ready = true
          break
        }
      } catch {}
      await delay(100)
    }
    check(ready && child.exitCode === null)
    await work()
  } finally {
    if (child.pid && child.exitCode === null) child.kill()
    await exited
  }
}
function reader() {
  const credentials = { email: randomUUID() + '@example.invalid', password: randomUUID() }
  let cookie = ''
  async function send(path, method = 'GET', body, status = 200) {
    const res = await fetch(api + path, {
      method,
      headers: { 'X-Tellurium-Client': '1', 'Content-Type': 'application/json', cookie },
      body: JSON.stringify(body),
      redirect: 'error',
      signal: AbortSignal.timeout(5000),
    })
    if (res.status !== status)
      throw Error('Unexpected HTTP status ' + res.status + ' (expected ' + status + ')')
    if (res.headers.has('set-cookie')) cookie = res.headers.get('set-cookie').split(';')[0]
    return status === 204 ? null : res.json()
  }
  return {
    send,
    register: () =>
      send(
        'auth/register',
        'POST',
        { ...credentials, display_name: profile, locale: 'en', theme: 'system' },
        201,
      ),
    login: () => send('auth/login', 'POST', credentials),
    put: (path, body = { enabled: true }) => send(path, 'PUT', body, 204),
  }
}
const first = reader(),
  second = reader()
const profile = randomUUID()
const snapshot = async (db) => {
  const tables = [
    'accounts',
    'reads',
    'bookmarks',
    'follows',
    'stories',
    'developments',
    'evidence',
    'ingestion_runs',
    'sources',
  ]
  const result = []
  for (const name of tables)
    result.push(
      await scalar(db, 'SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t))::text FROM ' + name + ' t'),
    )
  return JSON.stringify(result)
}
async function rehearse(dir) {
  stage = 'disposable PostgreSQL'
  cluster = await privatePostgres(root)
  const retire = (db, status = 0) =>
    command(bin('migrate'), ['--retire-provider-data'], env(db), status)
  check(retire(source, 1).stderr.toString().includes('requires migration 0019'))
  const file = join(dir, 'edition.enc')
  const backup = (mode, db, path = file, key = archiveKey, expected = 0) => {
    const p = command(
      process.execPath,
      ['tests/backup.mjs', mode, path],
      { DATABASE_URL: uri(db), TELLURIUM_BACKUP_KEY: key },
      expected,
    )
    if (expected) return check(!p.stdout.length && p.stderr.toString().trim() === 'Backup operation failed')
    check(!p.stderr.length && /^\{"bytes":\d+,"elapsed_ms":\d+\}$/.test(p.stdout.toString().trim()))
    return JSON.parse(p.stdout)
  }
  stage = 'synthetic intake'
  exec(source, 'fixture', 'initial')
  exec(source, 'fixture', 'duplicate')
  await query(source, "UPDATE sources SET enabled=false WHERE id='harbour-transit'")
  exec(source, 'worker', '--once')
  // Include one day-precision observation alongside the timed bulletins.
  await query(
    source,
    "UPDATE evidence SET date_only=true, published_at=date_trunc('day',published_at) WHERE id=(SELECT min(id) FROM evidence WHERE story_id <> 'route-24')",
  )
  const last = "SELECT max(finished_at)::text FROM ingestion_runs WHERE status='success'"
  check(await scalar(source, last))
  await server(source, async () => {
    stage = 'two readers'
    await first.register()
    await second.register()
    for (const [client, topic, id] of [
      [first, 'transport', 'route-24'],
      [second, 'climate', 'tidal-garden'],
    ]) {
      await client.put('topics/' + topic + '/follow')
      await client.put('stories/' + id + '/bookmark')
      const story = await client.send('stories/' + id)
      await client.put('stories/' + id + '/read', { revision: story.revision })
    }
    const original = await first.send(route)
    check(original.revision === 1 && original.sources.length === 2 && original.read_revision === 1)
  })
await query(
    source,
    "INSERT INTO provider_settings(reader_id,provider,model,key_ciphertext,context_ciphertext,key_version) VALUES ('demo','openai-compatible','fixture-model',decode(repeat('01',32),'hex'),decode(repeat('02',32),'hex'),3)",
  )
  await query(
    source,
    "INSERT INTO analysis_budgets(reader_id,window_started_at,last_attempt_at,attempts) VALUES ('demo',now(),now(),2)",
  )
  const providerSnapshot = (db) =>
    scalar(
      db,
      "SELECT jsonb_build_array(to_jsonb(p),to_jsonb(b))::text FROM provider_settings p JOIN analysis_budgets b USING (reader_id) WHERE reader_id='demo'",
    )
  const legacyBefore = await providerSnapshot(source)
  check(legacyBefore)
  const before = await snapshot(source)
  stage = 'encrypted dump'
  const created = backup('create', source)
  backup('create', source, file, archiveKey, 1)
  backup('verify', source)
  const bytes = readFileSync(file)
  check(![profile, archiveKey, uri(source)].some((value) => bytes.includes(Buffer.from(value))))
  stage = 'negative controls'
  const cut = join(dir, 'cut.enc')
  writeFileSync(cut, bytes.subarray(0, -1), { mode: 0o600 })
  backup('restore', target, cut, archiveKey, 1)
  backup('restore', target, file, '', 1)
  backup('restore', target, file, secret(), 1)
  check(!(await scalar(source, "SELECT EXISTS(SELECT FROM pg_database WHERE datname='restore_edition')")))
  stage = 'private restore'
  const restored = backup('restore', target)
  await query(target, 'CREATE TABLE restore_sentinel (id integer)')
  backup('restore', target, file, archiveKey, 1)
  check(await scalar(target, "SELECT to_regclass('public.restore_sentinel') IS NOT NULL"))
  await query(target, 'DROP TABLE restore_sentinel')
  exec(target, 'migrate')
  const version = (db) => scalar(db, 'SELECT max(version)::int FROM _sqlx_migrations WHERE success')
  check((await version(target)) === 19 && (await providerSnapshot(target)) === legacyBefore)
  check((await snapshot(target)) === before)
  check((await scalar(target, last)) === (await scalar(source, last)))
  check((await scalar(target, 'SELECT count(*)::int FROM sessions')) === 0)
  check((await scalar(target, 'SELECT count(*)::int FROM evidence WHERE date_only')) === 1)
  stage = 'explicit provider retirement on a second restored copy'
  const retirement = 'restore_provider_retirement'
  backup('restore', retirement)
  const blocked = retire(retirement, 1)
  check(blocked.stderr.toString().includes('legacy rows remain'))
  check((await version(retirement)) === 19 && (await providerSnapshot(retirement)) === legacyBefore)
  check((await scalar(retirement, 'SHOW tellurium.rights_quarantine')) === 'on')

  // Remove only synthetic rows from this dedicated restore.
  await query(retirement, "DELETE FROM analysis_budgets WHERE reader_id='demo'")
  await query(retirement, "DELETE FROM provider_settings WHERE reader_id='demo'")
  const readerLock = new pg.Client({ connectionString: uri(retirement) })
  try {
    await readerLock.connect()
    await readerLock.query('BEGIN READ ONLY')
    await readerLock.query('SELECT count(*) FROM provider_settings')
    check(retire(retirement, 1).stderr.toString().includes('lock timed out'))
  } finally {
    await readerLock.end()
  }
  check((await version(retirement)) === 19)
  retire(retirement)
  retire(retirement)
  exec(retirement, 'migrate')
  exec(retirement, 'worker', '--once')
  check((await version(retirement)) === 20)
  check(await scalar(
    retirement,
    "SELECT to_regclass('provider_settings') IS NULL AND to_regclass('analysis_budgets') IS NULL AND to_regclass('story_model_access') IS NOT NULL",
  ))
  check((await scalar(retirement, 'SHOW tellurium.rights_quarantine')) === 'on')
  check((await providerSnapshot(source)) === legacyBefore && (await providerSnapshot(target)) === legacyBefore)

  stage = 'release of test quarantine'
  check((await scalar(target, 'SELECT count(*)::int FROM visible_stories')) === 0)
  check((await scalar(target, 'SELECT count(*)::int FROM source_permissions WHERE display')) === 0)
  await query('postgres', "ALTER DATABASE restore_edition SET tellurium.rights_quarantine = 'off'")
  check(await scalar(target, "SELECT display FROM source_permissions WHERE id='northbank-bulletin'"))
  stage = 'idempotent fixture replay'
  exec(target, 'fixture', 'duplicate')
  stage = 'restored API startup'
  await server(target, async () => {
    for (const [client, topic, id] of [
      [first, 'transport', 'route-24'],
      [second, 'climate', 'tidal-garden'],
    ]) {
      stage = 'session revocation'
      check(!(await client.send('session')).user)
      await client.login()
      stage = 'private reading lists'
      for (const view of ['history', 'bookmarks']) {
        const { stories } = await client.send('stories?view=' + view)
        check(stories.length === 1 && stories[0].id === id)
      }
      const { stories } = await client.send('stories?view=following')
      check(stories.length && stories.every((s) => s.topic === topic))
    }
    stage = 'profile recovery'
    check((await first.send('session')).user.display_name === profile)
    stage = 'idempotent replay'
    const unchanged = await first.send(route)
    check(unchanged.revision === 1 && unchanged.unread_count === 0 && unchanged.timeline.length === 1)
    stage = 'one cited correction'
    await query(target, "UPDATE sources SET enabled=true WHERE id='harbour-transit'")
    exec(target, 'fixture', 'change')
    exec(target, 'fixture', 'change')
    const story = await first.send(route)
    const change = story.timeline[0]
    check(
      story.unread_count === 1 &&
        story.revision === 2 &&
        story.timeline.length === 2 &&
        change.previous_value === '08:15' &&
        change.new_value === '08:35' &&
        story.sources.some((s) => s.id === change.evidence_id && s.id === 'route-24-change'),
    )
    check((await second.send(route)).read_revision === null)
  })
  check(
    (await snapshot(source)) === before && (await scalar(source, 'SELECT count(*)::int FROM sessions')) === 2,
  )
  stage = 'reviewed withdrawal replay on a pre-withdrawal backup'
  const retired = 'restore_retired'
  backup('restore', retired)
  exec(retired, 'migrate')
  check((await scalar(retired, 'SELECT count(*)::int FROM visible_stories')) === 0)
  const decisionFile = join(dir, 'storage-withdrawal.json')
  const decision = {
    id: 'fixture-storage-revocation',
    source_id: 'harbour-transit',
    action: 'revoke-storage',
    reviewer: 'fixture-reviewer',
    policy_version: 'fixture-v1',
    scope: 'Synthetic timetable',
    terms_url: 'https://example.invalid/terms',
    decided_at: '2026-03-16',
    next_review_at: '2027-03-16',
  }
  writeFileSync(decisionFile, JSON.stringify(decision), { mode: 0o600, flag: 'wx' })
  for (let i = 0; i < 2; i++) {
    exec(retired, 'source_rights', 'apply', decisionFile, '--confirm', decision.id)
    exec(retired, 'source_rights', 'purge', decision.id, '--confirm', decision.id)
  }
  await query('postgres', "ALTER DATABASE restore_retired SET tellurium.rights_quarantine = 'off'")
  exec(retired, 'fixture', 'duplicate')
  check((await scalar(retired, "SELECT count(*)::int FROM visible_stories WHERE id='route-24'")) === 0)
  check((await scalar(retired, "SELECT count(*)::int FROM evidence WHERE story_id='route-24'")) === 0)
  check((await scalar(retired, "SELECT count(*)::int FROM visible_stories WHERE id='tidal-garden'")) === 1)
  check((await snapshot(source)) === before)
  stage = 'first-milestone backup'
  await query(source, 'CREATE DATABASE m1_rehearsal TEMPLATE template0')
  command(
    'cargo',
    [
      'test',
      '--locked',
      '--manifest-path',
      'backend/Cargo.toml',
      '--test',
      'timetable',
      'prepare_backup_snapshot',
      '--',
      '--ignored',
      '--exact',
    ],
    env('m1_rehearsal'),
  )
  const legacy = join(dir, 'legacy.enc')
  backup('create', 'm1_rehearsal', legacy)
  backup('restore', 'restore_m1', legacy)
  stage = 'first-milestone upgrade'
  exec('restore_m1', 'migrate')
  check((await scalar('restore_m1', 'SELECT count(*)::int FROM visible_stories')) === 0)
  await query('postgres', "ALTER DATABASE restore_m1 SET tellurium.rights_quarantine = 'off'")
  exec('restore_m1', 'fixture', 'duplicate')
  check((await scalar('restore_m1', "SELECT revision FROM reads WHERE reader_id='demo'")) === 1)
  check((await scalar('restore_m1', 'SELECT count(*)::int FROM evidence')) === 2)
  check((await scalar('restore_m1', 'SELECT count(*)::int FROM developments')) === 1)
  console.log(
    JSON.stringify({
      archive_bytes: statSync(file).size,
      backup_ms: created.elapsed_ms,
      restore_ms: restored.elapsed_ms,
      readers: 2,
      revision: 2,
      total_ms: Date.now() - start,
    }),
  )
}
const dir = mkdtempSync(join(tmpdir(), 'tellurium-restore-'))
try {
  await rehearse(dir)
} catch (error) {
  const diagnostic =
    error instanceof Error && /^Unexpected HTTP status [0-9]+ \(expected [0-9]+\)$/.test(error.message)
      ? ' (' + error.message + ')'
      : ''
  console.error('Rehearsal failed during ' + stage + diagnostic)
  process.exitCode = 1
} finally {
  rmSync(dir, { recursive: true, force: true })
}
