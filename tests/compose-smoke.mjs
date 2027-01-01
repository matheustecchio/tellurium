import assert from 'node:assert/strict'

// Dedicated Compose project only. Never fetch any upstream article, source or provider.
const origin = 'http://127.0.0.1:4187'
async function get(path) {
  assert.ok(path.startsWith('/') && !path.startsWith('//'))
  const response = await fetch(origin + path, { redirect: 'error', signal: AbortSignal.timeout(15_000) })
  assert.equal(response.status, 200, 'Compose local endpoint must be ready')
  return response
}
assert.equal((await (await get('/api/v1/health')).json()).status, 'ok')
let stories = []
for (let n = 0; n < 60; n++) {
  stories = (await (await get('/api/v1/stories')).json()).stories
  if (stories.length >= 6) break
  await new Promise(resolve => setTimeout(resolve, 1000))
}
assert.ok(stories.length >= 6 && stories.every(s => s.synthetic), 'Fixture worker must populate reporting')
assert.equal(stories.filter(s => s.id === 'route-24').length, 1)
const story = await (await get('/api/v1/stories/route-24')).json()
assert.equal(story.timeline[0].new_value, '08:35')
assert.equal(story.sources.length, 3)
const index = await (await get('/')).text()
const deep = await (await get('/stories/route-24')).text()
assert.equal(deep, index, 'Production deep link needs the app shell')
const assets = [...index.matchAll(/(?:src|href)="(\/assets\/[^"?#]+)"/g)].map(m => m[1])
assert.ok(assets.some(p => p.endsWith('.js')) && assets.some(p => p.endsWith('.css')))
for (const asset of assets) {
  const response = await get(asset)
  assert.ok(!response.headers.get('content-type')?.includes('text/html'), 'Assets must not resolve to the SPA fallback')
}
for (const path of ['/sw.js', '/manifest.webmanifest', '/favicon.ico', '/icon-192.png', '/icon-512.png', '/icon-maskable-512.png']) await get(path)
console.log('Compose API proxy, worker reporting, Route 24, deep link and production assets passed.')
