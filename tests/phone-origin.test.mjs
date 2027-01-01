import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { createServer } from 'node:http'
import { request } from 'node:https'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { phoneOrigin } from './phone-origin.mjs'

test('phone origin refuses wildcard, public and unnamed listeners', async () => {
  for (const address of [undefined, '', '0.0.0.0', '::', '8.8.8.8', '172.32.0.1', 'localhost'])
    await assert.rejects(phoneOrigin({ address, cert: '', key: '' }), /private IPv4/)
})

test('phone origin terminates trusted TLS and forwards to the loopback reader', async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'tellurium-phone-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const gitOpenSSL = 'C:/Program Files/Git/usr/bin/openssl.exe'
  const openssl = process.platform === 'win32' && existsSync(gitOpenSSL) ? gitOpenSSL : 'openssl'
  assert.equal(spawnSync(openssl, [
    'req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '1', '-subj', '/CN=fixture',
    '-addext', 'subjectAltName=IP:127.0.0.1', '-keyout', 'key.pem', '-out', 'cert.pem',
  ], { cwd: dir, stdio: 'ignore', timeout: 20_000 }).status, 0)
  const cert = readFileSync(join(dir, 'cert.pem'))

  const reader = createServer(async (req, res) => {
    const body = []
    for await (const chunk of req) body.push(chunk)
    res.writeHead(201, { 'set-cookie': 'fixture=1; HttpOnly', 'cache-control': 'no-store' })
    res.end(JSON.stringify([req.method, req.url, req.headers.host, Buffer.concat(body).toString()]))
  })
  reader.listen(0, '127.0.0.1')
  await once(reader, 'listening')
  t.after(() => reader.close())
  const target = reader.address().port
  const front = await phoneOrigin({
    address: '127.0.0.1', port: 0, target, cert, key: readFileSync(join(dir, 'key.pem')),
  })
  t.after(() => front.close())

  const send = (ca) => new Promise((resolve, reject) => {
    const req = request(
      { host: '127.0.0.1', port: front.address().port, path: '/api/v1/x?lang=pt-BR', method: 'PUT', ca, agent: false },
      (res) => {
        let text = ''
        res.on('data', (chunk) => { text += chunk })
        res.on('end', () => resolve({ status: res.statusCode, headers: res.headers, text }))
      },
    )
    req.on('error', reject)
    req.end('fixture body')
  })
  const response = await send(cert)
  assert.equal(response.status, 201)
  assert.equal(response.headers['cache-control'], 'no-store')
  assert.deepEqual(response.headers['set-cookie'], ['fixture=1; HttpOnly'])
  assert.deepEqual(JSON.parse(response.text), ['PUT', '/api/v1/x?lang=pt-BR', '127.0.0.1:' + target, 'fixture body'])
  await assert.rejects(send(undefined))

  await new Promise((resolve) => reader.close(resolve))
  assert.equal((await send(cert)).status, 502)
})
