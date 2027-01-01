// Private HTTPS front for a physical phone check. See docs/mobile-verification.md.
// It listens on one named private address and forwards to the loopback reader.
// Keep it off shared networks, stop it after the session and use synthetic data.
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { request } from 'node:http'
import { createServer } from 'node:https'
import { isIPv4 } from 'node:net'
import { pathToFileURL } from 'node:url'

const privateAddress = /^(127\.|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)/

export async function phoneOrigin({ address, port = 8443, target = 4187, cert, key }) {
  if (!isIPv4(address ?? '') || !privateAddress.test(address))
    throw Error('Name one private IPv4 address of this computer.')
  const host = '127.0.0.1:' + target
  const server = createServer({ cert, key, minVersion: 'TLSv1.2' }, (incoming, outgoing) => {
    const upstream = request(
      {
        host: '127.0.0.1',
        port: target,
        method: incoming.method,
        path: incoming.url,
        headers: { ...incoming.headers, host },
      },
      (response) => {
        outgoing.writeHead(response.statusCode, response.headers)
        response.pipe(outgoing)
      },
    )
    upstream.on('error', () => {
      if (!outgoing.headersSent) outgoing.writeHead(502)
      outgoing.end()
    })
    incoming.pipe(upstream)
  })
  server.listen(port, address)
  await once(server, 'listening')
  return server
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [address, certFile, keyFile] = process.argv.slice(2)
  if (!certFile || !keyFile) {
    console.error('Usage: node tests/phone-origin.mjs <private-ip> <certificate> <key>')
    process.exit(1)
  }
  await phoneOrigin({ address, cert: readFileSync(certFile), key: readFileSync(keyFile) })
  console.log('Serving https://' + address + ':8443 for 127.0.0.1:4187. Press Ctrl+C to stop.')
}
