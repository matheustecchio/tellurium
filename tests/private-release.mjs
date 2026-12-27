// Operates only on a fresh Compose project. Only fixture data and an invented
// TLS name are used. Command output is captured and never forwarded.
import { createHash, createPublicKey, randomBytes, randomUUID } from 'node:crypto'
import { spawnSync } from 'node:child_process'
import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  lstatSync,
  realpathSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import { request } from 'node:https'
import { basename, dirname, join, resolve } from 'node:path'
import { tmpdir } from 'node:os'
import { fileURLToPath } from 'node:url'
import { setTimeout as delay } from 'node:timers/promises'
import { chromium } from '@playwright/test'

const root = fileURLToPath(new URL('../', import.meta.url))
const parent = realpathSync(tmpdir())
const work = mkdtempSync(join(parent, 'tellurium-private-'))
const identity = lstatSync(work)
const project = 'tellurium-private-' + randomBytes(8).toString('hex')
const tls = join(work, 'tls')
const port = process.env.REHEARSAL_PORT || '4443'
const host = 'tellurium.invalid'
const origin = 'https://' + host + ':' + port
let cert,
  stage = 'setup',
  started = false
const check = (condition) => {
  if (!condition) throw Error('assertion')
}
const env = Object.fromEntries(
  Object.entries(process.env).filter(([name]) =>
    /^(PATH|HOME|USERPROFILE|SYSTEMROOT|WINDIR|TEMP|TMP|APPDATA|LOCALAPPDATA|LANG)$/i.test(name),
  ),
)
const envfile = join(work, 'compose.env')
const secret = () => randomBytes(32).toString('hex')
const markers = [
  secret(),
  secret(),
  randomUUID() + '@example.invalid',
  randomUUID(),
  'fixture-only-' + secret(),
  randomBytes(32).toString('base64'),
  'fixture-context-' + randomUUID(),
]
const [dbPassword, appPassword, email, password, providerKey, encryptionKey, contextMarker] = markers
const base = [
  '--context',
  'default',
  'compose',
  '--project-directory',
  root,
  '--env-file',
  envfile,
  '-p',
  project,
  '-f',
  join(root, 'compose.yaml'),
  '-f',
  join(root, 'infra/rehearsal.compose.yaml'),
]
function run(program, args, { expected = 0, input, binary = false, includeStderr = false } = {}) {
  const result = spawnSync(program, args, {
    env,
    cwd: root,
    input,
    windowsHide: true,
    timeout: 480000,
    maxBuffer: 16 * 1024 * 1024,
    encoding: binary ? undefined : 'utf8',
  })
  if (result.error || result.status !== expected)
    throw Error(
      program +
        ' ' +
        args.find((arg) =>
          ['up', 'down', 'ps', 'exec', 'logs', 'stop', 'restart', 'req', 'test'].includes(arg),
        ) +
        ' failed',
    )
  return includeStderr ? result.stdout + result.stderr : result.stdout
}
const docker = (...args) => run('docker', [...base, ...args])
const sql = (database, query) =>
  docker(
    'exec',
    '-T',
    'db',
    'psql',
    '-XAt',
    '--set=ON_ERROR_STOP=1',
    '-U',
    'postgres',
    '-d',
    database,
    '-c',
    query,
  ).trim()
const ops = () => JSON.parse(docker('exec', '-T', 'api', 'curl', '-fsS', 'http://127.0.0.1:8081/status'))
async function poll(fn, seconds = 25) {
  for (let i = 0; i < seconds * 2; i++) {
    try {
      const value = await fn()
      if (value) return value
    } catch {}
    await delay(500)
  }
  throw Error('rehearsal timed out')
}
function exchange(path, { method = 'GET', value, cookie, ca = cert, acceptHost = host, headers = {} } = {}) {
  return new Promise((ok, fail) => {
    const req = request(
      {
        host: '127.0.0.1',
        port: Number(port),
        servername: acceptHost,
        ca,
        path,
        method,
        timeout: 8000,
        headers: {
          Host: host,
          ...(cookie ? { Cookie: cookie } : {}),
          ...(value !== undefined ? { 'content-type': 'application/json', 'X-Tellurium-Client': '1' } : {}),
          ...headers,
        },
      },
      (res) => {
        const chunks = []
        res.on('data', (data) => chunks.push(data))
        res.on('end', () =>
          ok({ status: res.statusCode, headers: res.headers, body: Buffer.concat(chunks).toString() }),
        )
        res.on('error', fail)
      },
    )
    req.on('timeout', () => req.destroy(Error('probe timeout')))
    req.on('error', fail)
    req.end(value === undefined ? undefined : JSON.stringify(value))
  })
}
let session = ''
async function api(path, expected, method = 'GET', value) {
  const response = await exchange('/api/v1/' + path, { method, value, cookie: session })
  if (response.status !== expected)
    throw Error('unexpected status ' + response.status + ' expected ' + expected)
  check(response.headers['cache-control']?.includes('no-store'))
  if (response.headers['set-cookie']) {
    const set = response.headers['set-cookie'][0]
    check(/; Secure(?:;|$)/i.test(set) && /; HttpOnly/i.test(set) && /SameSite=Lax/i.test(set))
    session = set.split(';')[0]
    if (session.split('=')[1]) markers.push(session.split('=')[1])
  }
  return response.status === 204 ? null : JSON.parse(response.body)
}

async function browserBoundary(pin) {
  const browser = await chromium.launch({
    args: [
      '--no-proxy-server',
      '--host-resolver-rules=MAP ' + host + ' 127.0.0.1',
      '--ignore-certificate-errors-spki-list=' + pin,
    ],
  })
  const context = await browser.newContext()
  try {
    const page = await context.newPage()
    const offOrigin = []
    page.on('request', (req) => {
      const target = new URL(req.url())
      if (target.protocol === 'http:' || (target.protocol === 'https:' && target.origin !== origin))
        offOrigin.push(true)
    })
    await page.goto(origin + '/stories/route-24')
    await page.locator('.story-header').waitFor()
    check(await page.evaluate(() => window.isSecureContext))
    await page.waitForFunction(async () => Boolean((await navigator.serviceWorker.getRegistration())?.active))
    await page.reload()
    await page.waitForFunction(() => Boolean(navigator.serviceWorker.controller))
    check(
      await page.evaluate(async () => {
        const keys = await caches.keys()
        for (const name of keys)
          for (const req of await (await caches.open(name)).keys()) {
            if (new URL(req.url).pathname.startsWith('/api/')) return false
          }
        return keys.length > 0
      }),
    )
    check(offOrigin.length === 0)
    await context.setOffline(true)
    await page.goto(origin + '/stories/route-24')
    check((await page.title()).startsWith('Tellurium'))
  } finally {
    await context.close()
    await browser.close()
  }
}

async function rehearsal() {
  check(/^\d{4,5}$/.test(port) && Number(port) > 1024 && Number(port) < 65536)
  mkdirSync(tls, { mode: 0o755 })
  const keyFile = join(tls, 'tls.key'),
    certFile = join(tls, 'tls.crt')
  run('openssl', [
    'req',
    '-x509',
    '-newkey',
    'rsa:2048',
    '-nodes',
    '-days',
    '1',
    '-subj',
    '/CN=' + host,
    '-addext',
    'subjectAltName=DNS:' + host,
    '-addext',
    'extendedKeyUsage=serverAuth',
    '-keyout',
    keyFile,
    '-out',
    certFile,
  ])
  chmodSync(keyFile, 0o444) // readable by the unprivileged web service inside the private bind
  cert = readFileSync(certFile)
  const pin = createHash('sha256')
    .update(createPublicKey(cert).export({ format: 'der', type: 'spki' }))
    .digest('base64')
  writeFileSync(
    envfile,
    [
      'POSTGRES_PASSWORD=' + dbPassword,
      'APP_DB_PASSWORD=' + appPassword,
      'AI_ENCRYPTION_KEY=' + encryptionKey,
      'REHEARSAL_TLS_DIR=' + tls.replaceAll('\\', '/'),
      'REHEARSAL_PORT=' + port,
      'WORKER_INTERVAL_SECONDS=60',
      'INGESTION_MODE=fixtures',
      'ALLOW_LIVE_SOURCES=false',
    ].join('\n') + '\n',
    { mode: 0o600, flag: 'wx' },
  )
  stage = 'private container startup'
  check(
    run('docker', [
      '--context',
      'default',
      'ps',
      '-aq',
      '--filter',
      'label=com.docker.compose.project=' + project,
    ]).trim() === '',
  )
  started = true
  docker('up', '--wait', '--wait-timeout', '210', '--build')

  stage = 'listener inventory and TLS'
  const containers = docker('ps', '--format', 'json').trim()
  const inventory = containers.startsWith('[')
    ? JSON.parse(containers)
    : containers.split('\n').map((line) => JSON.parse(line))
  check(inventory.length === 4)
  for (const entry of inventory) {
    const ports = (entry.Publishers || []).filter((p) => p.PublishedPort > 0)
    if (entry.Service === 'web')
      check(ports.length === 1 && ports[0].URL === '127.0.0.1' && ports[0].PublishedPort === Number(port))
    else check(ports.length === 0)
    const membership = run('docker', [
      '--context',
      'default',
      'inspect',
      entry.ID,
      '--format',
      '{{json .NetworkSettings.Networks}}',
    ])
    check(
      Object.keys(JSON.parse(membership)).sort().join(',') ===
        (entry.Service === 'web' ? project + '_default,' + project + '_ingress' : project + '_default'),
    )
  }
  const networks = run('docker', [
    '--context',
    'default',
    'network',
    'inspect',
    project + '_default',
    '--format',
    '{{.Internal}}',
  ]).trim()
  check(networks === 'true')
  check(
    await exchange('/', { ca: Buffer.alloc(0) }).then(
      () => false,
      () => true,
    ),
  )
  check(
    await exchange('/', { acceptHost: 'elsewhere.invalid' }).then(
      () => false,
      () => true,
    ),
  )
  check((await exchange('/', { headers: { Host: 'elsewhere.invalid' } })).status === 421)
  const outside = await exchange('/api/v1/status')
  check(outside.status === 404 && !outside.body.includes('pool_capacity'))
  const oversized = await exchange('/api/v1/auth/register', {
    method: 'POST',
    value: { oversized: 'x'.repeat(17000) },
  })
  check(oversized.status === 413)
  stage = 'PWA over HTTPS'
  await poll(async () => (await exchange('/api/v1/stories/route-24')).status === 200)
  await browserBoundary(pin)

  stage = 'synthetic session and bounded traffic'
  await api('auth/register', 201, 'POST', {
    email,
    password,
    display_name: 'Rehearsal reader',
    locale: 'en',
    theme: 'system',
  })
  const route = 'stories/route-24'
  const before = await api(route, 200)
  await api(route + '/read', 204, 'PUT', { revision: before.revision })
  await api(route + '/bookmark', 204, 'PUT', { enabled: true })
  const original = await api(route, 200)
  const assertReader = async () => {
    const snapshot = await api(route, 200)
    check(snapshot.read_revision === original.read_revision && snapshot.bookmarked)
    check(snapshot.sources.length === original.sources.length)
    check(JSON.stringify(snapshot.sources) === JSON.stringify(original.sources))
  }
  for (let batch = 0; batch < 4; batch++) {
    await Promise.all(Array.from({ length: 6 }, () => api(route, 200)))
  }
  const overview = ops()
  check(
    overview.http.requests >= 24 &&
      overview.database.probe_ok &&
      overview.database.pool_capacity >= overview.database.pool_connections,
  )
  check(overview.ingestion.success_24h >= 3 && overview.ingestion.last_useful_ingest_at)

  stage = 'stopped worker and stalled source'
  docker('stop', 'worker')
  const stopped = docker('ps', '-a', '--status', 'exited', '-q', 'worker').trim()
  check(stopped.length > 0)
  check((await api('health', 200)).status === 'ok')
  sql(
    'tellurium',
    "UPDATE sources SET last_success_at=clock_timestamp()-interval '2 hours' WHERE id='harbour-transit'",
  )
  check(ops().ingestion.stale_sources >= 1)
  await api('sources', 200)
  await assertReader()
  docker('up', '-d', 'worker')

  stage = 'provider failure with no provider egress'
  await api('provider', 200, 'PUT', {
    provider: 'openai-compatible',
    model: 'fixture-model',
    api_key: providerKey,
  })
  await api(route + '/analysis', 503, 'POST', {
    consent: true,
    revision: original.revision,
    provider: 'openai-compatible',
    model: 'fixture-model',
    endpoint: 'https://mock-provider.invalid/v1',
    context: contextMarker,
  })
  check(ops().provider.failures === 1 && ops().database.probe_ok)
  await assertReader()

  stage = 'database outage and restart'
  docker('stop', 'db')
  await poll(() => ops().database.probe_ok === false)
  docker('up', '-d', 'db')
  await poll(() => ops().database.probe_ok === true, 45)
  docker('restart', 'api')
  await poll(async () => (await api('health', 200)).status === 'ok', 45)
  await assertReader()

  stage = 'failed upgrade and isolated restore'
  const archive = run(
    'docker',
    [
      ...base,
      'exec',
      '-T',
      'db',
      'pg_dump',
      '--no-owner',
      '--no-acl',
      '--format=custom',
      '--exclude-table-data=public.sessions',
      '--exclude-table-data=public.account_challenges',
      '--exclude-table-data=public.account_attempt_limits',
      '-U',
      'postgres',
      '-d',
      'tellurium',
    ],
    { binary: true },
  )
  check(archive.length > 100)
  function restore(name) {
    sql('postgres', 'CREATE DATABASE ' + name + ' WITH OWNER tellurium TEMPLATE template0')
    sql('postgres', 'REVOKE ALL ON DATABASE ' + name + ' FROM PUBLIC')
    sql('postgres', 'ALTER DATABASE ' + name + " SET tellurium.rights_quarantine='on'")
    run(
      'docker',
      [
        ...base,
        'exec',
        '-T',
        'db',
        'pg_restore',
        '--exit-on-error',
        '--single-transaction',
        '--no-owner',
        '--no-acl',
        '-U',
        'postgres',
        '--role=tellurium',
        '-d',
        name,
      ],
      { input: archive },
    )
  }
  restore('restore_upgrade_failure')
  restore('restore_checked')
  sql('restore_upgrade_failure', "UPDATE _sqlx_migrations SET checksum=decode('00','hex') WHERE version=1")
  const migrate = (name) => [
    ...base,
    'exec',
    '-T',
    'api',
    'sh',
    '-c',
    'export DATABASE_URL="${DATABASE_URL%/*}/' + name + '"; exec migrate',
  ]
  run('docker', migrate('restore_upgrade_failure'), { expected: 1 })
  run('docker', migrate('restore_checked'))
  check(sql('restore_checked', 'SELECT count(*) FROM sessions') === '0')
  check(sql('restore_checked', 'SELECT count(*) FROM visible_stories') === '0')
  check(
    Number(sql('restore_checked', "SELECT max(revision) FROM reads WHERE story_id='route-24'")) ===
      original.read_revision,
  )
  check(
    Number(sql('restore_checked', "SELECT count(*) FROM evidence WHERE story_id='route-24'")) ===
      original.sources.length,
  )
  await assertReader()
  const logs = run('docker', [...base, 'logs', '--no-color'], { includeStderr: true })
  check(!markers.some((value) => logs.includes(value)))
  console.log(
    'Private HTTPS, PWA, secure sessions, telemetry, four fault modes, restart and quarantined restore passed.',
  )
}
try {
  await rehearsal()
} catch (error) {
  const hint =
    /^(unexpected status \d+ expected \d+|(?:openssl|docker|cargo) (?:up|down|ps|exec|logs|stop|restart|req|test|undefined) failed|rehearsal timed out)$/.test(
      error?.message,
    )
      ? ' (' + error.message + ')'
      : ''
  console.error('Private rehearsal failed during ' + stage + hint)
  process.exitCode = 1
} finally {
  try {
    if (started) {
      docker('down', '--volumes', '--remove-orphans')
      check(
        run('docker', [
          '--context',
          'default',
          'ps',
          '-aq',
          '--filter',
          'label=com.docker.compose.project=' + project,
        ]).trim() === '',
      )
      check(
        run('docker', [
          '--context',
          'default',
          'volume',
          'ls',
          '-q',
          '--filter',
          'label=com.docker.compose.project=' + project,
        ]).trim() === '',
      )
      check(
        run('docker', [
          '--context',
          'default',
          'network',
          'ls',
          '-q',
          '--filter',
          'label=com.docker.compose.project=' + project,
        ]).trim() === '',
      )
    }
    const current = lstatSync(work)
    check(
      realpathSync(work) === work &&
        dirname(work) === parent &&
        /^tellurium-private-[\w-]+$/.test(basename(work)) &&
        current.dev === identity.dev &&
        current.ino === identity.ino,
    )
    rmSync(work, { recursive: true })
  } catch {
    console.error('Private rehearsal teardown could not be verified')
    process.exitCode = 1
  }
}
