import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { createServer } from 'node:https'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const gitOpenSSL = 'C:/Program Files/Git/usr/bin/openssl.exe'
const openssl = process.platform === 'win32' && existsSync(gitOpenSSL) ? gitOpenSSL : 'openssl'
const root = fileURLToPath(new URL('../', import.meta.url))
const dir = mkdtempSync(join(tmpdir(), 'tellurium-native-https-'))
const cert = join(dir, 'fixture.crt')
const key = join(dir, 'fixture.key')
let server
try {
  const certificate = spawnSync(
    openssl,
    [
      'req',
      '-x509',
      '-newkey',
      'rsa:2048',
      '-nodes',
      '-days',
      '1',
      '-subj',
      '/CN=Tellurium Native Test',
      '-addext',
      'subjectAltName=IP:127.0.0.1',
      '-addext',
      'extendedKeyUsage=serverAuth',
      '-keyout',
      key,
      '-out',
      cert,
    ],
    { stdio: 'ignore', windowsHide: true, timeout: 10000 },
  )
  assert.equal(certificate.status, 0, 'Fixture certificate generation failed')
  const requests = []
  server = createServer(
    { key: readFileSync(key), cert: readFileSync(cert), minVersion: 'TLSv1.2' },
    (req, res) => {
      requests.push(req.url)
      res.setHeader('content-type', 'application/json')
      if (
        req.url === '/api/v1/auth/login' &&
        req.method === 'POST' &&
        req.headers['x-tellurium-client'] === '1'
      ) {
        res.setHeader('set-cookie', 'tellurium_session=stub-session; Secure; HttpOnly; SameSite=Lax')
        req.resume()
        res.end('{}')
      } else if (req.url === '/api/v1/stories') {
        res.writeHead(302, { location: '/api/v1/session?redirected' }).end()
      } else {
        res.end(JSON.stringify({ authenticated: req.headers.cookie === 'tellurium_session=stub-session' }))
      }
    },
  )
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  const cargo = spawn(
    'cargo',
    [
      'test',
      '--locked',
      '--manifest-path',
      'desktop/src-tauri/Cargo.toml',
      'transport::tests::native_https_trust_and_origin',
      '--',
      '--ignored',
    ],
    {
      cwd: root,
      stdio: 'inherit',
      windowsHide: true,
      env: {
        ...process.env,
        DESKTOP_TEST_TLS_CERT: cert,
        DESKTOP_TEST_TLS_PORT: String(server.address().port),
      },
    },
  )
  const [code] = await once(cargo, 'exit')
  assert.equal(code, 0, 'Windows native TLS test failed')
  assert.deepEqual(requests, ['/api/v1/auth/login', '/api/v1/session', '/api/v1/stories'])
  console.log(
    'Native transport accepts the intended TLS origin and refuses untrusted certificates, wrong names and redirects.',
  )
} finally {
  if (server?.listening) await new Promise((resolve) => server.close(resolve))
  rmSync(dir, { recursive: true })
}
