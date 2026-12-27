// Disposable loopback database, local mailbox and two real API processes.
import { randomBytes, randomUUID } from 'node:crypto'
import { spawn } from 'node:child_process'
import { createServer } from 'node:http'
import { once } from 'node:events'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { setTimeout as delay } from 'node:timers/promises'
import { chromium } from '@playwright/test'
import pg from 'pg'
import { integrationUrl, privatePostgres } from './private-postgres.mjs'

const root = fileURLToPath(new URL('../', import.meta.url))
const bin = (name) =>
  resolve(root, 'backend/target/debug', name + (process.platform === 'win32' ? '.exe' : ''))
const check = (condition) => {
  if (!condition) throw Error('assertion')
}
const children = []
const messages = []
let stage = 'startup'
let browser, db, admin, schema
const mail = createServer(async (req, res) => {
  try {
    if (req.method !== 'POST' || req.url !== '/mail') {
      res.writeHead(404).end()
      return
    }
    const chunks = []
    let length = 0
    for await (const part of req) {
      length += part.length
      if (length > 4096) {
        res.writeHead(413).end()
        return
      }
      chunks.push(part)
    }
    const delivered = JSON.parse(Buffer.concat(chunks).toString())
    check(delivered.code.length === 43)
    messages.push(delivered)
    res.writeHead(204).end()
  } catch {
    res.writeHead(400).end()
  }
})

function start(program, args, env) {
  const child = spawn(program, args, { cwd: root, env, stdio: 'ignore', windowsHide: true })
  child.on('error', () => {})
  children.push(child)
  return child
}
async function stop(child) {
  if (child.pid && child.exitCode === null && child.signalCode === null) {
    const ended = once(child, 'exit')
    child.kill()
    await ended
  }
}
async function finish(child) {
  const [code] = await once(child, 'exit')
  check(code === 0)
}
async function port() {
  const probe = createServer().listen(0, '127.0.0.1')
  await once(probe, 'listening')
  const used = probe.address().port
  await new Promise((resolve) => probe.close(resolve))
  return used
}
async function ready(addr, child) {
  for (let n = 0; n < 100; n++) {
    check(child.pid && child.exitCode === null)
    try {
      if ((await fetch(addr, { signal: AbortSignal.timeout(600), redirect: 'error' })).ok) return
    } catch {}
    await delay(120)
  }
  throw Error('readiness')
}
const apiRoot = (p) => 'http://127.0.0.1:' + p + '/api/v1/'
async function send(base, path, status, body, cookie, method = body ? 'POST' : 'GET', extra = {}) {
  const res = await fetch(base + path, {
    method,
    headers: {
      'X-Tellurium-Client': '1',
      'Content-Type': 'application/json',
      ...(cookie ? { cookie } : {}),
      ...extra,
    },
    ...(body ? { body: JSON.stringify(body) } : {}),
    redirect: 'error',
    signal: AbortSignal.timeout(8000),
  })
  if (res.status !== status) throw Error('unexpected status ' + res.status + ' expected ' + status)
  check(res.headers.get('cache-control')?.includes('no-store'))
  return res
}
const token = (res) => res.headers.get('set-cookie')?.split(';')[0]
const mailbox = (email, purpose) =>
  messages.findLast((item) => item.recipient === email && item.purpose === purpose)

async function submit(page) {
  const primary = page.locator('form button.primary')
  await primary.focus()
  await page.keyboard.press('Enter')
}
async function type(page, selector, value) {
  await page.locator(selector).focus()
  await page.keyboard.insertText(value)
}
async function signup(app, locale, a, b) {
  const email = randomUUID() + '@example.invalid'
  const first = randomUUID(),
    changed = randomUUID(),
    recovered = randomUUID()
  const ctx = await browser.newContext()
  try {
    await ctx.addInitScript((lang) => localStorage.setItem('tellurium.locale', lang), locale)
    const page = await ctx.newPage()
    const privateMarkers = [first, changed, recovered]
    let leaked = false
    const inspect = (value) => {
      if (privateMarkers.some((marker) => value.includes(marker))) leaked = true
    }
    page.on('request', (request) => {
      inspect(request.url())
      inspect(request.headers().referer || '')
    })
    page.on('console', (event) => inspect(event.text()))
    page.setDefaultTimeout(7500)
    stage = locale + ' signup form'
    await page.goto(app + '/signup')
    await type(page, '#email', email)
    check((await page.locator('#password').count()) === 0)
    const registered = page.waitForResponse((r) => r.url().includes('/auth/register') && r.status() === 202)
    await submit(page)
    await registered
    stage = locale + ' verification delivery'
    const code = mailbox(email, 'verify')
    check(code?.locale === locale)
    privateMarkers.push(code.code)
    await send(b, 'auth/login', 401, { email, password: first })
    stage = locale + ' confirm contact'
    await page.locator('a[href="/verify-contact"]').focus()
    await page.keyboard.press('Enter')
    await type(page, '#contact-email', email)
    await type(page, '#contact-code', code.code)
    await type(page, '#contact-name', 'Synthetic reader')
    await type(page, '#contact-password', first)
    const verified = page.waitForResponse((r) => r.url().includes('/auth/verify') && r.status() === 201)
    await submit(page)
    await verified
    stage = locale + ' verified account and secure cookie'
    await page.waitForURL(app + '/')
    const profile = await page.evaluate(async () => (await (await fetch('/api/v1/session')).json()).user)
    check(profile?.locale === locale)
    check(
      (await ctx.cookies()).some((item) => item.name === 'tellurium_session' && item.secure && item.httpOnly),
    )
    stage = locale + ' verification replay and second session'
    const preferences = { display_name: 'Synthetic reader', locale, theme: 'system' }
    await send(b, 'auth/verify', 400, { email, code: code.code, password: first, preferences })
    const second = token(await send(b, 'auth/login', 200, { email, password: first }))
    check(second)
    stage = locale + ' password change form'
    await page.goto(app + '/settings/security')
    await page.locator('#security-action').focus()
    await type(page, '#security-password', first)
    await type(page, '#security-new', changed)
    const changedResponse = page.waitForResponse(
      (r) => r.url().endsWith('/account/password') && r.status() === 204,
    )
    await submit(page)
    stage = locale + ' password rotation results'
    const changedCookie = (await (await changedResponse).headerValue('set-cookie')).split(';')[0]
    check((await (await send(b, 'session', 200, null, second)).json()).user === null)
    await send(b, 'auth/login', 401, { email, password: first })

    // Expiry and purpose binding are tested against the real second replica.
    stage = locale + ' recovery expiry and purpose'
    await send(b, 'auth/recover', 204, { email, locale })
    const expired = mailbox(email, 'recover')
    check(expired)
    await db.query(
      "UPDATE account_challenges SET expires_at=clock_timestamp()-interval '1 second' WHERE email=$1",
      [email],
    )
    await send(b, 'auth/reset', 400, { email, password: recovered, code: expired.code })
    await send(a, 'auth/reset', 400, { email, password: recovered, code: code.code })
    stage = locale + ' recovery form'
    await page.goto(app + '/recover')
    await type(page, '#contact-email', email)
    const requested = page.waitForResponse((r) => r.url().endsWith('/auth/recover') && r.status() === 204)
    await submit(page)
    await requested
    stage = locale + ' recovery delivery'
    const reset = mailbox(email, 'recover')
    check(reset && reset.code !== expired.code && reset.locale === locale)
    privateMarkers.push(reset.code)
    check(await page.evaluate(() => location.search === '' && location.hash === ''))
    await type(page, '#contact-code', reset.code)
    await type(page, '#contact-password', recovered)
    const resetReply = page.waitForResponse((r) => r.url().endsWith('/auth/reset') && r.status() === 204)
    await submit(page)
    stage = locale + ' recovery completion'
    await resetReply
    check((await (await send(b, 'session', 200, null, changedCookie)).json()).user === null)
    await send(b, 'auth/reset', 400, { email, password: first, code: reset.code })
    await send(a, 'auth/login', 401, { email, password: changed })
    check(!leaked)
    return {
      email,
      id: profile.id,
      password: recovered,
      cookie: token(await send(a, 'auth/login', 200, { email, password: recovered })),
    }
  } finally {
    await ctx.close()
  }
}

try {
  let database
  if (process.env.DATABASE_URL) {
    const url = integrationUrl(process.env.DATABASE_URL)
    admin = new pg.Client({ connectionString: url.href })
    await admin.connect()
    const owned = 'test_account_' + randomBytes(12).toString('hex')
    await admin.query('CREATE SCHEMA "' + owned + '"')
    schema = owned
    url.searchParams.set('options', '-csearch_path=' + schema)
    database = url.href
  } else {
    database = await privatePostgres(root)
  }
  db = new pg.Client({ connectionString: database })
  await db.connect()
  mail.listen(0, '127.0.0.1')
  await once(mail, 'listening')
  const env = {
    ...process.env,
    DATABASE_URL: database,
    SESSION_SECURE: 'true',
    ALLOW_EXTERNAL_AI: 'false',
    AI_ENCRYPTION_KEY: randomBytes(32).toString('base64'),
    AI_KEY_VERSION: '1',
    AI_PREVIOUS_KEYS: '',
    ALLOW_LIVE_SOURCES: 'false',
    INGESTION_MODE: 'fixtures',
    ACCOUNT_REGISTRATION: 'verified',
    ACCOUNT_MAIL_SINK_PORT: String(mail.address().port),
  }
  const pa = await port(),
    pb = await port(),
    pw = await port()
  const a = apiRoot(pa),
    b = apiRoot(pb),
    app = 'http://127.0.0.1:' + pw
  for (const [p, base] of [
    [pa, a],
    [pb, b],
  ]) {
    const api = start(bin('api'), [], { ...env, BIND_ADDR: '127.0.0.1:' + p })
    await ready(base + 'health', api)
  }
  await finish(start(bin('fixture'), ['initial'], env))
  const web = start(
    process.execPath,
    [
      resolve(root, 'frontend/node_modules/vite/bin/vite.js'),
      'preview',
      '--outDir',
      resolve(root, 'frontend/dist'),
      '--host',
      '127.0.0.1',
      '--port',
      String(pw),
      '--strictPort',
      '--config',
      resolve(root, 'frontend/vite.config.ts'),
    ],
    { ...env, TELLURIUM_API_PORT: String(pa) },
  )
  await ready(app, web)
  browser = await chromium.launch()
  stage = 'English keyboard account flow'
  const reader = await signup(app, 'en', a, b)
  stage = 'Portuguese keyboard account flow'
  const other = await signup(app, 'pt-BR', a, b)
  stage = 'isolated session review, export and deletion'
  const secondary = token(
    await send(b, 'auth/login', 200, { email: reader.email, password: reader.password }),
  )
  const sessions = await (await send(a, 'account/sessions', 200, null, reader.cookie)).json()
  check(sessions.sessions.length === 2 && sessions.sessions.filter((item) => item.current).length === 1)
  await send(b, 'account/sessions/revoke-others', 204, { password: reader.password }, reader.cookie)
  check((await (await send(a, 'session', 200, null, secondary)).json()).user === null)
  await send(a, 'topics/transport/follow', 204, { enabled: true }, reader.cookie, 'PUT')
  await send(a, 'stories/route-24/bookmark', 204, { enabled: true }, reader.cookie, 'PUT')
  await send(a, 'stories/route-24/read', 204, { revision: 1 }, reader.cookie, 'PUT')
  const marker = 'synthetic local context'
  await send(
    a,
    'provider',
    200,
    { provider: 'deterministic', model: 'local-v1', context: marker },
    reader.cookie,
    'PUT',
  )
  const data = await (
    await send(b, 'account/export', 200, { password: reader.password }, reader.cookie)
  ).json()
  check(
    data.account.id === reader.id &&
      data.provider.context === marker &&
      data.reading.follows.length === 1 &&
      data.reading.bookmarks.length === 1 &&
      data.reading.reads.length === 1,
  )
  check(!/token_hash|password_hash|ciphertext/.test(JSON.stringify(data)))
  await send(b, 'account/export', 401, { password: reader.password }, other.cookie)
  await send(a, 'account', 400, { password: reader.password, confirmation: 'wrong' }, reader.cookie, 'DELETE')
  await send(
    a,
    'account',
    204,
    { password: reader.password, confirmation: 'DELETE' },
    reader.cookie,
    'DELETE',
  )
  check((await (await send(b, 'session', 200, null, reader.cookie)).json()).user === null)
  check((await (await send(b, 'session', 200, null, other.cookie)).json()).user.id === other.id)
  for (const table of ['accounts', 'sessions', 'provider_settings', 'reads', 'follows', 'bookmarks']) {
    const field = table === 'accounts' ? 'id' : 'reader_id'
    const result = await db.query('SELECT count(*)::int AS total FROM ' + table + ' WHERE ' + field + '=$1', [
      reader.id,
    ])
    check(result.rows[0].total === 0)
  }
  await send(b, 'stories/route-24', 200)
  stage = 'cross-replica rate limit and generic recovery'
  const stranger = randomUUID() + '@example.invalid'
  await send(a, 'auth/recover', 204, { email: stranger, locale: 'en' })
  check(!mailbox(stranger, 'recover'))
  for (let i = 0; i < 10; i++)
    await send(i % 2 ? a : b, 'auth/login', 401, { email: stranger, password: randomUUID() }, null, 'POST', {
      'X-Forwarded-For': '198.51.100.' + i,
    })
  await send(b, 'auth/login', 429, { email: stranger, password: randomUUID() })
  console.log(
    'Both locales, contact verification, password change, recovery, session revocation, export, erasure and shared rate limits passed.',
  )
} catch (error) {
  const message = /^unexpected status \d+ expected \d+$/.test(error?.message)
    ? ' (' + error.message + ')'
    : ''
  console.error(
    'Account rehearsal failed during ' +
      stage +
      message +
      (error?.name === 'TimeoutError' ? ' (timeout)' : ''),
  )
  process.exitCode = 1
} finally {
  await browser?.close()
  for (const child of children.reverse()) await stop(child)
  if (mail.listening) await new Promise((resolve) => mail.close(resolve))
  await db?.end()
  if (schema) await admin.query('DROP SCHEMA "' + schema + '" CASCADE')
  await admin?.end()
}
