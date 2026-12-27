import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash, createPublicKey } from 'node:crypto'
import { once } from 'node:events'
import { mkdtempSync, readFileSync, rmSync, rmdirSync, existsSync } from 'node:fs'
import { createServer } from 'node:https'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { verifyPrivatePwa } from './private-pwa.mjs'

const script = readFileSync(new URL('../frontend/public/sw.js', import.meta.url), 'utf8')
const app = `<!doctype html><title>Tellurium fixture</title><main></main><script>
  const main = document.querySelector('main');
  if (navigator.onLine) {
    main.innerHTML = '<header class="story-header">Fictional story</header>';
    navigator.serviceWorker.register('/sw.js');
  } else {
    main.innerHTML = '<section class="notice" role="alert">Offline fixture</section>';
  }
</script>`

test('private PWA stages distinguish activation failure and private cache pollution', async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'tellurium-pwa-'))
  const key = join(dir, 'fixture.key')
  const cert = join(dir, 'fixture.crt')
  t.after(() => {
    rmSync(key, { force: true })
    rmSync(cert, { force: true })
    rmdirSync(dir)
  })
  const gitOpenSSL = 'C:/Program Files/Git/usr/bin/openssl.exe'
  const openssl = process.platform === 'win32' && existsSync(gitOpenSSL) ? gitOpenSSL : 'openssl'
  assert.equal(spawnSync(openssl, [
    'req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '1',
    '-subj', '/CN=tellurium.invalid', '-addext', 'subjectAltName=DNS:tellurium.invalid',
    '-keyout', key, '-out', cert,
  ], { stdio: 'ignore', timeout: 10_000 }).status, 0)
  const certificate = readFileSync(cert)
  const pin = createHash('sha256')
    .update(createPublicKey(certificate).export({ format: 'der', type: 'spki' }))
    .digest('base64')

  for (const [mode, expected] of [
    ['healthy', 'pwa.same-origin'],
    ['missing-shell-asset', 'pwa.worker-activation'],
    ['cached-api', 'pwa.cache-isolation'],
  ]) {
    await t.test(mode, async (t) => {
      const activation = Promise.withResolvers()
      const server = createServer({ cert: certificate, key: readFileSync(key) }, async ({ url }, res) => {
        if (url === '/sw.js') {
          res.setHeader('content-type', 'text/javascript')
          res.end(mode === 'cached-api' ? script.replace('"/index.html",', '"/index.html", "/api/v1/session",') : script)
        } else if (url === '/icon-192.png' && mode === 'missing-shell-asset') {
          await activation.promise
          res.writeHead(503).end()
        } else {
          res.setHeader('content-type', 'text/html; charset=utf-8')
          res.end(app)
        }
      })
      server.listen(0, '127.0.0.1')
      await once(server, 'listening')
      t.after(() => new Promise(resolve => server.close(resolve)))
      const origin = 'https://tellurium.invalid:' + server.address().port
      let step
      const validate = verifyPrivatePwa({
        origin, pin, timeout: 5_000,
        stage: (value) => {
          step = value
          if (value === 'pwa.worker-activation') activation.resolve()
        },
      })
      if (mode === 'healthy') await validate
      else await assert.rejects(validate)
      assert.equal(step, expected)
    })
  }
})
