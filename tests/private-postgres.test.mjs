import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, readdirSync, rmdirSync } from 'node:fs'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { integrationUrl } from './private-postgres.mjs'

test('both clients use the same local integration target', () => {
  for (const host of ['127.0.0.1', 'localhost', '[::1]']) {
    const uri = 'postgresql://verifier@' + host + ':55437/integration?sslmode=disable'
    assert.equal(integrationUrl(uri).href, uri)
  }
  for (const input of [
    '', 'invalid', 'https://localhost/integration', 'postgres://localhost/tellurium',
    'postgres://example.invalid/integration',
  ]) {
    assert.throws(() => integrationUrl(input))
  }
})

test('the runner rejects connection and schema overrides before starting any services', () => {
  for (const suffix of [
    '?host=localhost', '?%68ost=127.0.0.1', '?port=55439', '?dbname=other',
    '?options=unused-private-sentinel', '?sslmode=typo', '?sslmode=disable&sslmode=require', '#fragment',
  ]) {
    const uri = new URL('postgres://verifier@127.0.0.1:55437/integration' + suffix)
    uri.password = 'unused-private-sentinel'
    assert.throws(() => integrationUrl(uri.href), (err) => {
      assert.doesNotMatch(err.message, /unused-private-sentinel/)
      return true
    })
  }
})

function runWithMissingTools() {
  const temp = mkdtempSync(join(tmpdir(), 'tellurium-guard-'))
  try {
    const run = fileURLToPath(new URL('./run.mjs', import.meta.url))
    const result = spawnSync(process.execPath, [run, '--tour-check', '--local-db', '--skip-build'], {
      env: {
        ...process.env,
        DATABASE_URL: 'unused-private-sentinel',
        PG_BIN: join(temp, 'missing-tools'),
        TEMP: temp, TMP: temp, TMPDIR: temp,
      },
      encoding: 'utf8',
      windowsHide: true,
      timeout: 15_000,
    })
    assert.equal(result.status, 1)
    assert.doesNotMatch(result.stdout + result.stderr, /unused-private-sentinel/)
    assert.deepEqual(readdirSync(temp), [])
    return result.stderr
  } finally {
    rmdirSync(temp)
  }
}

test('a missing PostgreSQL tool leaves no initialization password or data directory', () => {
  assert.match(runWithMissingTools(), /Temporary PostgreSQL failed/)
})

test('the disposable database refuses an occupied port and leaves its owner listening', async () => {
  const other = createServer().listen(55440, '127.0.0.1')
  await once(other, 'listening')
  try {
    assert.match(runWithMissingTools(), /EADDRINUSE/)
    assert.equal(other.listening, true)
  } finally {
    other.close()
  }
})
