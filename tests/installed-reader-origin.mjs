// Use a private guest-only fixture to verify startup without a debugging port.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { lstatSync, mkdtempSync, realpathSync, rmSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { basename, dirname, join, resolve } from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'
import { fileURLToPath } from 'node:url'

assert.equal(process.platform, 'win32')
const root = fileURLToPath(new URL('../', import.meta.url))
const override = process.env.TELLURIUM_TEST_INSTALLED_EXE
const app = realpathSync(override ?? resolve(root, 'desktop/src-tauri/target/release/tellurium-desktop.exe'))
if (override) {
  const installation = dirname(app)
  const rehearsal = dirname(installation)
  assert.equal(process.env.GITHUB_ACTIONS, 'true')
  assert.equal(process.env.RUNNER_ENVIRONMENT, 'github-hosted')
  assert.equal(dirname(rehearsal), realpathSync(process.env.RUNNER_TEMP))
  assert.match(basename(rehearsal), /^tellurium-nsis-[a-f0-9]{32}$/)
  assert.equal(basename(installation), 'application')
}
assert.equal(basename(app), 'tellurium-desktop.exe')

const guest = Promise.withResolvers()
const fixture = createServer((request, response) => {
  response.setHeader('Cache-Control', 'private, no-store')
  response.setHeader('Content-Type', 'application/json')
  if (request.method === 'GET' && request.url === '/api/v1/session') {
    guest.resolve(!request.headers.cookie)
    response.end('{"user":null}')
  } else {
    response.writeHead(404).end('{}')
  }
})
const parent = realpathSync(tmpdir())
const profile = mkdtempSync(join(parent, 'tellurium-installed-profile-'))
const identity = lstatSync(profile)
const deadline = new AbortController()
let child
try {
  fixture.listen(0, '127.0.0.1')
  await once(fixture, 'listening')
  const env = Object.fromEntries(
    Object.entries(process.env).filter(([key]) =>
      /^(SystemRoot|SYSTEMDRIVE|WINDIR|TEMP|TMP|Path|LOCALAPPDATA|APPDATA|ProgramFiles.*|USERPROFILE|COMSPEC|PATHEXT|USERNAME|HOMEDRIVE|HOMEPATH|ProgramData|PROCESSOR_ARCHITECTURE)$/i.test(key),
    ),
  )
  env.TELLURIUM_API_ORIGIN = 'http://127.0.0.1:' + fixture.address().port
  env.WEBVIEW2_USER_DATA_FOLDER = profile
  child = spawn(app, [], { cwd: dirname(app), env, windowsHide: true, stdio: 'ignore' })
  const observed = await Promise.race([
    guest.promise,
    once(child, 'exit').then(() => { throw Error('Reader exited before requesting its guest session') }),
    delay(30000, null, { signal: deadline.signal }).then(() => { throw Error('Reader did not reach its private fixture API') }),
  ])
  assert.equal(observed, true, 'New reader sent a session cookie')
  console.log('Packaged reader started and reached its intended private API as a guest.')
} finally {
  deadline.abort()
  if (child?.pid && child.exitCode === null) {
    const exited = once(child, 'exit')
    const stop = spawn('taskkill.exe', ['/T', '/F', '/PID', String(child.pid)], {
      windowsHide: true,
      stdio: 'ignore',
    })
    if ((await once(stop, 'exit').catch(() => [1]))[0] !== 0 && child.exitCode === null) child.kill()
    await exited
  }
  if (fixture.listening) {
    await new Promise(resolve => {
      fixture.close(resolve)
      fixture.closeAllConnections()
    })
  }
  const current = lstatSync(profile)
  assert.equal(realpathSync(profile), profile)
  assert.equal(dirname(profile), parent)
  assert.equal(current.ino, identity.ino)
  assert.equal(current.dev, identity.dev)
  rmSync(profile, { recursive: true, maxRetries: 10, retryDelay: 300 })
}
