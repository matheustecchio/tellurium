import assert from 'node:assert/strict'
import { randomBytes, randomUUID } from 'node:crypto'
import { execFileSync } from 'node:child_process'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { checkResponse } from './validate.mjs'

const api = new URL(process.env.TEST_API_URL ?? 'http://127.0.0.1:8080/api/v1/')
assert.ok(['127.0.0.1', 'localhost', '[::1]'].includes(api.hostname), 'Use a local test API')
assert.ok(api.pathname.endsWith('/api/v1/') && !api.username && !api.password)
const root = fileURLToPath(new URL('../backend/', import.meta.url))

export function runBinary(name, args, extra = {}) {
  const binary = process.env[name.toUpperCase() + '_BIN'] ?? resolve(root, 'target/debug', name)
  execFileSync(binary, args, {
    cwd: root,
    stdio: 'inherit',
    env: { ...process.env, ...extra, INGESTION_MODE: 'fixtures', ALLOW_LIVE_SOURCES: 'false' }
  })
}

export function account() {
  return {
    display_name: 'Local reader', email: randomUUID() + '@example.test',
    password: randomBytes(22).toString('hex'), locale: 'en', theme: 'system'
  }
}

export function client() {
  let cookie
  return async function request(operation, route, { method = 'GET', body, status = 200, clientHeader = true, extraHeaders = {} } = {}) {
    const target = new URL(route, api)
    assert.equal(target.origin, api.origin)
    const headers = { ...extraHeaders }
    if (cookie) headers.Cookie = cookie
    if (body !== undefined) headers['Content-Type'] = 'application/json'
    if (method !== 'GET' && clientHeader) headers['X-Tellurium-Client'] = '1'
    const res = await fetch(target, {
      method, headers, body: JSON.stringify(body), redirect: 'error',
      signal: AbortSignal.timeout(15_000)
    })
    assert.equal(res.status, status, `HTTP status for ${operation}`)
    const set = res.headers.get('set-cookie')
    if (set) {
      assert.ok(set.toLowerCase().includes('httponly'), 'Unprotected cookie')
      assert.ok(/samesite=(lax|strict)/i.test(set), 'Missing SameSite cookie policy')
      cookie = set.split(';')[0]
    }
    const raw = await res.text()
    const data = raw ? JSON.parse(raw) : undefined
    checkResponse(operation, status, data)
    return data
  }
}
