// Start the same API, worker and Vite frontend used by the local Compose stack.
// Local development only. No package installation, database resets or public listeners.
import { execFileSync, spawn } from 'node:child_process'
import { existsSync, mkdirSync, writeFileSync, unlinkSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { setTimeout as delay } from 'node:timers/promises'

const root = fileURLToPath(new URL('../', import.meta.url))
const backend = join(root, 'backend')
const frontend = join(root, 'frontend')
const local = join(root, '.local')
const database = join(local, 'native-db')
const envFile = join(root, '.env')
const args = new Set(process.argv.slice(2))
if (args.has('--help') || [...args].some(arg => !['--local-db', '--preview', '--personal-rss', '--live-sources'].includes(arg))) {
  console.log('Usage: node scripts/dev.mjs [--local-db] [--preview] [--personal-rss] [--live-sources]')
  console.log('Use --local-db for a dedicated native PostgreSQL cluster. Set PG_BIN if necessary.')
  console.log('Use --preview after npm run build in frontend/ to exercise the production PWA.')
  process.exit(args.has('--help') ? 0 : 1)
}
const personal = args.has('--personal-rss')
const live = args.has('--live-sources')
if ((personal || live) && !args.has('--local-db')) {
  throw Error('Personal RSS and live collection require the dedicated local database edition.')
}
if (existsSync(envFile)) process.loadEnvFile(envFile)
const pg = name => process.env.PG_BIN ? join(resolve(root, process.env.PG_BIN), name) : name
const debug = resolve(backend, process.env.CARGO_TARGET_DIR || 'target', 'debug')
const vite = join(frontend, 'node_modules', 'vite', 'bin', 'vite.js')
const port = args.has('--preview') ? '4173' : '5173'
const apiPort = process.env.TELLURIUM_API_PORT || '18080'
if (!/^\d{2,5}$/.test(apiPort) || Number(apiPort) < 1024 || Number(apiPort) > 65535) {
  throw Error('TELLURIUM_API_PORT must be a port between 1024 and 65535.')
}
const children = new Set()
let startedDatabase = false
let stopping = false
let exitStatus = 0

// Explicitly separate Vite from all application secrets and provider configuration.
const publicEnv = Object.fromEntries(Object.entries(process.env).filter(([name]) =>
  /^(PATH|HOME|USERPROFILE|TEMP|TMP|APPDATA|LOCALAPPDATA|SYSTEMROOT|WINDIR|COMSPEC|PATHEXT|LANG|TERM)$/i.test(name)
))

function nativeDatabase() {
  const name = 'tellurium'
  const password = process.env.APP_DB_PASSWORD
  if (!password || !/^[a-zA-Z0-9_-]{24,}$/.test(password)) {
    throw Error('Run node scripts/init-env.mjs first, or set a URL-safe APP_DB_PASSWORD.')
  }
  mkdirSync(local, { recursive: true })
  if (!existsSync(join(database, 'PG_VERSION'))) {
    const pwfile = join(local, 'init-password-' + process.pid)
    writeFileSync(pwfile, password, { mode: 0o600, flag: 'wx' })
    try {
      execFileSync(pg('initdb'), [
        '-D', database, '-U', name, '--pwfile=' + pwfile,
        '--auth=scram-sha-256', '--encoding=UTF8', '--locale=C',
      ], { stdio: 'inherit', env: publicEnv })
    } finally {
      unlinkSync(pwfile)
    }
  }
  const dbPort = '55439'
  execFileSync(pg('pg_ctl'), [
    'start', '-D', database, '-o', '-h 127.0.0.1 -p ' + dbPort, '-l', join(local, 'native-db.log'), '-w',
  ], { stdio: 'inherit', env: publicEnv })
  startedDatabase = true
  return `postgresql://${name}:${password}@127.0.0.1:${dbPort}/postgres`
}

function launch(program, params, cwd, env) {
  const child = spawn(program, params, { cwd, env, windowsHide: true, stdio: 'inherit' })
  children.add(child)
  child.once('error', () => { console.error('Could not launch a local service.'); stop(1) })
  child.once('exit', code => {
    children.delete(child)
    if (!stopping) stop(code ?? 1)
  })
}

function stop(code) {
  if (stopping) return
  stopping = true
  exitStatus = code
  for (const child of children) child.kill()
}

async function start() {
  if (!existsSync(vite)) throw Error('Run npm ci in frontend/ before starting development.')
  if (args.has('--preview') && !existsSync(join(frontend, 'dist/index.html'))) {
    throw Error('Run npm run build in frontend/ before previewing the PWA.')
  }
  const url = args.has('--local-db') ? nativeDatabase() : process.env.DATABASE_URL ??
    (process.env.APP_DB_PASSWORD && `postgresql://tellurium:${process.env.APP_DB_PASSWORD}@127.0.0.1:${process.env.DB_PORT || 5432}/tellurium`)
  if (!url) throw Error('Set DATABASE_URL or use --local-db with a generated .env file.')
  execFileSync('cargo', ['build', '--locked', '--bins'], { cwd: backend, stdio: 'inherit' })

  const common = { ...publicEnv, DATABASE_URL: url, ALLOW_LIVE_SOURCES: 'false' }
  const apiEnv = {
    ...common, BIND_ADDR: '127.0.0.1:' + apiPort, SESSION_SECURE: 'false',
    AI_KEY_VERSION: process.env.AI_KEY_VERSION || '1', AI_PREVIOUS_KEYS: process.env.AI_PREVIOUS_KEYS || '',
    AI_ENCRYPTION_KEY: process.env.AI_ENCRYPTION_KEY || '', ALLOW_EXTERNAL_AI: 'false',
    ALLOW_LIVE_SOURCES: String(live),
    ...(args.has('--local-db') && process.env.AI_LOCAL_PORT && process.env.AI_LOCAL_MODEL
      ? {
          AI_LOCAL_PORT: process.env.AI_LOCAL_PORT, AI_LOCAL_MODEL: process.env.AI_LOCAL_MODEL,
          AI_LOCAL_DISABLE_THINKING: process.env.AI_LOCAL_DISABLE_THINKING || 'false',
        } : {}),
    ...(personal ? { PERSONAL_RSS_BIND_ADDR: '127.0.0.1:4188' } : {}),
  }
  const workerEnv = { ...common, INGESTION_MODE: 'fixtures', WORKER_INTERVAL_SECONDS: '900' }
  // Start the reader against an already populated local edition.
  execFileSync(join(debug, 'worker'), ['--once'], { cwd: backend, env: workerEnv, stdio: 'inherit' })
  launch(join(debug, 'api'), [], backend, apiEnv)
  launch(join(debug, 'worker'), [], backend, workerEnv)
  if (live) {
    launch(join(debug, 'worker'), [], backend, {
      ...common, ALLOW_LIVE_SOURCES: 'true', INGESTION_MODE: 'live',
      WORKER_INTERVAL_SECONDS: process.env.WORKER_INTERVAL_SECONDS || '900',
      WORKER_HEARTBEAT_PATH: join(local, 'official-feed-preview.heartbeat'),
    })
  }
  const deadline = Date.now() + 30_000
  while (!stopping) {
    try {
      const res = await fetch('http://127.0.0.1:' + apiPort + '/api/v1/health', { signal: AbortSignal.timeout(1500) })
      if (res.ok && (await res.json()).status === 'ok') break
    } catch { /* The API is binding its listener. */ }
    if (Date.now() > deadline) throw Error('Local API did not become ready.')
    await delay(250)
  }
  if (stopping) return
  launch(process.execPath, [
    vite, ...(args.has('--preview') ? ['preview'] : []),
    '--host', '127.0.0.1', '--port', port, '--strictPort',
  ], frontend, {
    ...publicEnv, TELLURIUM_API_PORT: apiPort,
    ...(personal ? { VITE_PERSONAL_RSS: 'true' } : {}),
  })
  console.log(`Starting the local reader at http://127.0.0.1:${port}/ with ${live ? 'fixtures and enabled official sources' : 'fixtures'}. Press Ctrl+C to stop.`)
}

process.on('SIGINT', () => stop(0))
process.on('SIGTERM', () => stop(0))
process.on('exit', () => {
  if (startedDatabase) {
    try {
      execFileSync(pg('pg_ctl'), ['stop', '-D', database, '-m', 'fast', '-w'], {
        stdio: 'inherit', env: publicEnv,
      })
    } catch {
      console.error('Check the local database status with pg_ctl.')
      process.exitCode = 1
    }
  }
})
try {
  await start()
} catch (error) {
  // Avoid printing child process options or environment variables.
  console.error(error.cmd || error.path ? 'Local startup failed. Check Rust, PostgreSQL, ports and .env.' : error.message)
  stop(1)
}
process.on('beforeExit', () => { process.exitCode = exitStatus })
