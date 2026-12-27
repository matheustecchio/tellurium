// Offline, bounded local backups. No connections to application services.
import { randomBytes, createCipheriv, createDecipheriv } from 'node:crypto'
import { openSync, closeSync, readFileSync, writeFileSync, fstatSync, fsyncSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import pg from 'pg'

const magic = Buffer.from('Tellurium-PG18-v1\0')
const limit = 256 * 1024 * 1024
const check = (ok) => {
  if (!ok) throw Error()
}

function archive(file, data) {
  const descriptor = openSync(file, data ? 'wx' : 'r', 0o600)
  try {
    const stat = fstatSync(descriptor)
    check(stat.isFile() && stat.size <= limit + magic.length + 28)
    if (process.platform !== 'win32') check((stat.mode & 0o077) === 0)
    if (!data) return readFileSync(descriptor)
    writeFileSync(descriptor, data)
    fsyncSync(descriptor)
  } finally {
    closeSync(descriptor)
  }
}

function seal(key, dump) {
  const nonce = randomBytes(12)
  const cipher = createCipheriv('aes-256-gcm', key, nonce)
  cipher.setAAD(magic)
  return Buffer.concat([magic, nonce, cipher.update(dump), cipher.final(), cipher.getAuthTag()])
}

function unseal(key, bytes) {
  const i = magic.length
  check(bytes.length > i + 28 && bytes.subarray(0, i).equals(magic))
  const cipher = createDecipheriv('aes-256-gcm', key, bytes.subarray(i, i + 12))
  cipher.setAAD(magic)
  cipher.setAuthTag(bytes.subarray(-16))
  const dump = Buffer.concat([cipher.update(bytes.subarray(i + 12, -16)), cipher.final()])
  check(dump.subarray(0, 5).toString() === 'PGDMP')
  return dump
}

function tool(name, args, url, input) {
  const dir = process.env.PG_CLIENT_BIN || process.env.PG_BIN
  const executable = name + (process.platform === 'win32' ? '.exe' : '')
  const bin = dir
    ? join(resolve(fileURLToPath(new URL('../', import.meta.url)), dir), executable)
    : executable
  const env = Object.fromEntries(
    Object.entries(process.env).filter(([k]) =>
      /^(path|systemroot|windir|temp|tmp|home|userprofile|lang)$/i.test(k),
    ),
  )
  Object.assign(env, {
    PGHOST: url.hostname,
    PGPORT: url.port,
    PGDATABASE: url.pathname.slice(1),
    PGUSER: decodeURIComponent(url.username),
    PGPASSWORD: decodeURIComponent(url.password),
    PGCONNECT_TIMEOUT: '5',
  })
  const run = (options, input) => {
    const p = spawnSync(bin, options, { input, env, windowsHide: true, maxBuffer: limit, timeout: 300000 })
    check(!p.error && p.status === 0)
    return p.stdout
  }
  check(/PostgreSQL\) 18\./.test(run(['--version']).toString()))
  return run(['--no-password', ...args], input)
}

async function database(url, fn) {
  const client = new pg.Client({ connectionString: url.href, connectionTimeoutMillis: 5000 })
  try {
    await client.connect()
    const { rows } = await client.query('SHOW server_version_num')
    check(Math.trunc(Number(rows[0].server_version_num) / 10000) === 18)
    return await fn(client)
  } finally {
    await client.end()
  }
}

async function main() {
  const [mode, file, extra] = process.argv.slice(2)
  check(file && !extra && ['create', 'verify', 'restore'].includes(mode))
  const key = Buffer.from(process.env.TELLURIUM_BACKUP_KEY || '', 'base64')
  check(key.length === 32 && key.toString('base64') === process.env.TELLURIUM_BACKUP_KEY)
  const dump = mode === 'create' ? null : unseal(key, archive(file))
  if (mode === 'verify') return dump.length

  const url = new URL(process.env.DATABASE_URL)
  check(
    ['postgresql:', 'postgres:'].includes(url.protocol) &&
      url.hostname === '127.0.0.1' &&
      url.port &&
      url.username &&
      url.password &&
      !url.search &&
      !url.hash &&
      /^\/[a-z][a-z0-9_]{0,62}$/.test(url.pathname),
  )
  if (mode === 'create') {
    await database(url, async (client) => {
      const result = await client.query("SELECT to_regclass('public.stories') IS NOT NULL AS ready")
      check(result.rows[0].ready)
    })
    const plain = tool(
      'pg_dump',
      [
        '--format=custom',
        '--no-owner',
        '--no-acl',
        '--exclude-table-data=public.sessions',
        '--exclude-table-data=public.account_challenges',
        '--exclude-table-data=public.account_attempt_limits',
      ],
      url,
    )
    check(plain.length <= limit)
    archive(file, seal(key, plain))
    check(unseal(key, archive(file)).equals(plain))
    return plain.length
  }

  const name = url.pathname.slice(1)
  check(/^restore_[a-z0-9_]+$/.test(name))
  const control = new URL('/postgres', url)
  tool('pg_restore', ['--list'], url, dump)
  // CREATE DATABASE is the atomic existence check. Never clean, drop or reuse a target.
  await database(control, async (client) => {
    await client.query('CREATE DATABASE "' + name + '" TEMPLATE template0 ALLOW_CONNECTIONS false')
    await client.query('REVOKE ALL ON DATABASE "' + name + '" FROM PUBLIC')
    await client.query('ALTER DATABASE "' + name + "\" SET tellurium.rights_quarantine = 'on'")
    await client.query('ALTER DATABASE "' + name + '" ALLOW_CONNECTIONS true')
  })
  tool(
    'pg_restore',
    ['--dbname', name, '--single-transaction', '--exit-on-error', '--no-owner', '--no-acl'],
    url,
    dump,
  )
  await database(url, async (client) => {
    for (const table of ['sessions', 'account_challenges', 'account_attempt_limits']) {
      const { rows } = await client.query('SELECT to_regclass($1) IS NOT NULL AS present', [
        'public.' + table,
      ])
      if (rows[0].present) await client.query('DELETE FROM public.' + table)
    }
  })
  return dump.length
}

const start = Date.now()
try {
  const bytes = await main()
  console.log(JSON.stringify({ bytes, elapsed_ms: Date.now() - start }))
} catch {
  console.error('Backup operation failed')
  process.exitCode = 1
}
