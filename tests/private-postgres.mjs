// An optional, disposable PostgreSQL instance for a local verification run.
// Only PG_BIN is read from the application environment file.
import { execFileSync } from 'node:child_process'
import { randomBytes } from 'node:crypto'
import {
  existsSync, lstatSync, mkdtempSync, readFileSync, realpathSync, rmSync, unlinkSync, writeFileSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { parseEnv } from 'node:util'
import pg from 'pg'

// Validate the URI shared by node-postgres and SQLx before either client
// connects. The runner owns the schema and supplies its own search path.
export function integrationUrl(database) {
  if (!database) throw new Error('Set DATABASE_URL to a dedicated integration database')
  let url
  try {
    url = new URL(database)
  } catch {
    throw new Error('DATABASE_URL must be a PostgreSQL connection URI')
  }
  if (!['postgres:', 'postgresql:'].includes(url.protocol)) throw new Error('Use a PostgreSQL connection URI')
  if (url.pathname !== '/integration') throw new Error('Database must be named integration')
  if (!['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname)) throw new Error('Database must be local')
  const modes = url.searchParams.getAll('sslmode')
  if (url.hash || url.searchParams.size !== modes.length || modes.length > 1 ||
      modes.some(mode => !['disable', 'allow', 'prefer', 'require', 'verify-ca', 'verify-full'].includes(mode))) {
    throw new Error('Only one optional sslmode is permitted on the integration database URI')
  }
  return url
}

export async function privatePostgres(root) {
  const localFile = join(root, '.env')
  const bin = process.env.PG_BIN || (existsSync(localFile) && parseEnv(readFileSync(localFile, 'utf8')).PG_BIN)
  const tools = Object.fromEntries(Object.entries(process.env).filter(([key]) =>
    /^(PATH|HOME|USERPROFILE|TEMP|TMP|APPDATA|LOCALAPPDATA|SYSTEMROOT|WINDIR|COMSPEC|PATHEXT|LANG|TERM)$/i.test(key)
  ))
  const execute = (command, args) => execFileSync(bin ? join(resolve(root, bin), command) : command, args, {
    env: tools, stdio: 'ignore', windowsHide: true,
  })
  const temp = realpathSync(tmpdir())
  const work = mkdtempSync(join(temp, 'tellurium-verify-'))
  const identity = lstatSync(work)
  const data = join(work, 'data')
  const passwordFile = join(work, 'init-password')
  const password = randomBytes(32).toString('hex')
  const target = `postgresql://verifier:${password}@127.0.0.1:55440/`
  let started = false
  function close() {
    try {
      // Only remove this exact temporary directory after our server has exited.
      const current = lstatSync(work)
      if (dirname(work) !== temp || realpathSync(work) !== work || !current.isDirectory() ||
          identity.dev !== current.dev || identity.ino !== current.ino) throw Error()
      if (started) execute('pg_ctl', ['stop', '-D', data, '-m', 'fast', '-w'])
      if (existsSync(join(data, 'postmaster.pid'))) throw Error()
      rmSync(work, { recursive: true, maxRetries: 3 })
    } catch {
      console.error('Could not confirm temporary PostgreSQL shutdown and cleanup. Inspect only ' + work)
      process.exitCode = 1
    }
  }
  process.once('exit', close)
  try {
    writeFileSync(passwordFile, password, { flag: 'wx', mode: 0o600 })
    try {
      execute('initdb', [
        '-D', data, '-U', 'verifier', '--pwfile=' + passwordFile,
        '--auth=scram-sha-256', '--encoding=UTF8', '--locale=C',
      ])
    } finally {
      unlinkSync(passwordFile)
    }
    execute('pg_ctl', [
      'start', '-D', data, '-o', '-h 127.0.0.1 -p 55440 -c unix_socket_directories=',
      '-l', join(work, 'postgres.log'), '-w',
    ])
    started = true
    const db = new pg.Client({ connectionString: target + 'postgres', connectionTimeoutMillis: 5000 })
    try {
      await db.connect()
      await db.query('CREATE DATABASE integration')
    } finally {
      await db.end()
    }
    console.log('Temporary PostgreSQL is ready on loopback port 55440.')
    return target + 'integration'
  } catch {
    // Errors from PostgreSQL commands and pg can include private connection parameters.
    throw new Error('Temporary PostgreSQL failed. Check initdb, pg_ctl, PG_BIN and loopback port 55440. Run as a regular user.')
  }
}
