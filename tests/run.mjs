// Own only an unpredictable schema in the explicitly supplied integration database.
import { randomBytes } from 'node:crypto'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import net from 'node:net'
import pg from 'pg'
import { integrationUrl, privatePostgres } from './private-postgres.mjs'
import { localRuntime } from './local-runtime.mjs'
import { qualificationTarget, qualifyLocalModel } from './local-model-qualification.mjs'

const root = fileURLToPath(new URL('../', import.meta.url))
const walkthrough = process.argv.includes('--tour') || process.argv.includes('--tour-check')
const qualification = process.argv.includes('--qualify-local-model')
  ? qualificationTarget(process.env)
  : null
if (qualification && (walkthrough || process.argv.includes('--desktop'))) {
  throw Error('Run local model qualification separately from browser tours and desktop tests.')
}
const schema = 'integration_' + randomBytes(16).toString('hex')
const privateDatabase = process.argv.includes('--local-db')
if (privateDatabase) await free(55440)
const database = privateDatabase ? await privatePostgres(root) : process.env.DATABASE_URL
const url = integrationUrl(database)
const db = new pg.Client({ connectionString: url.href })
const children = []
let created = false
let runtime
let qualificationStage = 'startup'
const suffix = process.platform === 'win32' ? '.exe' : ''
const binary = (name) => resolve(root, 'backend', process.env.CARGO_TARGET_DIR || 'target', 'debug', name + suffix)
const env = {
  ...process.env,
  AI_KEY_VERSION: '1',
  AI_PREVIOUS_KEYS: '',
  AI_ENCRYPTION_KEY: randomBytes(32).toString('base64'),
  ALLOW_EXTERNAL_AI: 'false',
  AI_LOCAL_PORT: '',
  AI_LOCAL_MODEL: '',
  ALLOW_LIVE_SOURCES: 'false',
  INGESTION_MODE: 'fixtures',
  SESSION_SECURE: 'false',
  ACCOUNT_REGISTRATION: 'local',
  ACCOUNT_MAIL_SINK_PORT: '',
  BIND_ADDR: '127.0.0.1:18187',
  TELLURIUM_API_PORT: '18187',
  TEST_API_URL: 'http://127.0.0.1:18187/api/v1/',
  FIXTURE_BIN: binary('fixture'),
  WORKER_BIN: binary('worker'),
  ADMIN_BIN: binary('admin'),
  SOURCE_RIGHTS_BIN: binary('source_rights'),
}
function start(command, args, cwd = root, quiet = false) {
  // No shell interpolation and no inherited application logs containing private state.
  const child = spawn(command, args, { cwd, env, stdio: quiet ? 'ignore' : 'inherit', windowsHide: true })
  child.on('error', () => {})
  children.push(child)
  return child
}
async function run(command, args, cwd = root) {
  const child = start(command, args, cwd)
  const [code] = await once(child, 'exit')
  if (code !== 0) throw new Error('Verification command failed')
}
async function free(port) {
  const server = net.createServer()
  server.listen(port, '127.0.0.1')
  await once(server, 'listening')
  await new Promise((resolve) => server.close(resolve))
}
async function ready(address, child) {
  for (let n = 0; n < 120; n++) {
    if (!child.pid || child.exitCode !== null || child.signalCode !== null)
      throw new Error('Service exited before readiness')
    try {
      if ((await fetch(address, { signal: AbortSignal.timeout(1000) })).ok) return
    } catch {}
    await new Promise((resolve) => setTimeout(resolve, 250))
  }
  throw new Error('Service readiness timed out')
}
async function stop(child) {
  if (!child.pid || child.exitCode !== null || child.signalCode !== null) return
  const exited = once(child, 'exit')
  child.kill()
  await exited
}
async function resetApi(previous) {
  await stop(previous)
  await db.query(`DROP SCHEMA "${schema}" CASCADE`)
  created = false
  await db.query(`CREATE SCHEMA "${schema}"`)
  created = true
  const fresh = start(binary('api'), [], root, true)
  await ready(env.TEST_API_URL + 'health', fresh)
  return fresh
}

async function browserJourney(api, skipBuild) {
  if (!walkthrough) {
    // Timetable requires an empty schema; reader then proves worker replay in the same schema.
    await run(process.execPath, ['contracts/timetable.mjs'])
    await run(process.execPath, ['contracts/reader.mjs'])
    // Browser sequence needs its own initial route, independent of HTTP regressions.
    api = await resetApi(api)
  }
  await run(binary('fixture'), ['initial'])
  const web = start(
    process.execPath,
    // A read-only tour may share existing static files with the development
    // preview on 4173. It still owns separate, checked API and HTTP ports.
    [
      'node_modules/vite/bin/vite.js', 'preview', '--port', '4187', '--strictPort',
      ...(skipBuild && walkthrough ? ['--bypass-lock'] : []),
    ],
    resolve(root, 'frontend'),
    true,
  )
  await ready('http://127.0.0.1:4187', web)
  if (walkthrough) {
    const { tour } = await import('./tour.mjs')
    await tour({
      automatic: process.argv.includes('--tour-check'),
      portuguese: process.argv.includes('--pt-BR'),
      async runFixture(stage, id) {
        if (id) env.FIXTURE_READER_ID = id
        try {
          await run(binary('fixture'), [stage])
        } finally {
          delete env.FIXTURE_READER_ID
        }
      },
      runWorker: () => run(binary('worker'), ['--once']),
    })
  } else {
    await run(process.execPath, ['node_modules/@playwright/test/cli.js', 'test'], resolve(root, 'tests'))
  }
  if (process.argv.includes('--desktop')) {
    // The browser suite can withdraw fixture rights. Keep that state out of
    // the packaged-reader journey and seed a complete edition independently.
    await resetApi(api)
    await run(binary('worker'), ['--once'])
    env.TELLURIUM_TEST_DESKTOP = '1'
    await run(process.execPath, ['tests/windows-reader.mjs'])
  }
}

try {
  await free(18187)
  if (!qualification) await free(4187)
  await db.connect()
  await db.query(`CREATE SCHEMA "${schema}"`)
  created = true
  console.log('Disposable integration schema: ' + schema)
  // SQLx and node-postgres both honor options; exclude public from lookup entirely.
  url.searchParams.set('options', `-csearch_path=${schema}`)
  env.DATABASE_URL = url.href
  const skipBuild = process.argv.includes('--skip-build')
  if (!skipBuild) {
    await run('cargo', ['build', '--locked', '--bins'], resolve(root, 'backend'))
    if (!qualification) {
      await run(process.execPath, ['node_modules/typescript/bin/tsc', '-b'], resolve(root, 'frontend'))
      await run(process.execPath, ['node_modules/vite/bin/vite.js', 'build'], resolve(root, 'frontend'))
    }
  }
  if (qualification) {
    env.AI_LOCAL_PORT = qualification.port
    env.AI_LOCAL_MODEL = qualification.model
  } else if (!walkthrough) {
    runtime = await localRuntime()
    env.AI_LOCAL_PORT = String(runtime.port)
    env.AI_LOCAL_MODEL = 'fixture-runtime'
  }
  const api = start(binary('api'), [], root, true)
  await ready(env.TEST_API_URL + 'health', api)
  if (qualification) {
    // Both clients must use the disposable schema for the rights probe.
    await db.query(`SET search_path TO "${schema}"`)
    await run(binary('worker'), ['--once'])
    const passed = await qualifyLocalModel({
      target: qualification, db,
      stage: value => { qualificationStage = value },
      async disable() {
        await stop(api)
        env.AI_LOCAL_PORT = ''
        env.AI_LOCAL_MODEL = ''
        const disabled = start(binary('api'), [], root, true)
        await ready(env.TEST_API_URL + 'health', disabled)
      },
    })
    if (!passed) process.exitCode = 1
  } else {
    await browserJourney(api, skipBuild)
  }
} catch {
  // Never serialize errors that might include a connection URL, credentials or response body.
  console.error(
    qualification
      ? 'Local model qualification failed during ' + qualificationStage + '.'
      : 'Integrated verification failed; inspect the named test assertion, service readiness or local configuration.',
  )
  process.exitCode = 1
} finally {
  try {
    for (const child of children.reverse()) await stop(child)
    if (created) await db.query(`DROP SCHEMA "${schema}" CASCADE`)
  } catch {
    console.error('Owned test resources could not be fully cleaned up; no shared schema was targeted.')
    process.exitCode = 1
  } finally {
    await runtime?.close()
    await db.end().catch(() => {
      process.exitCode = 1
    })
  }
}
