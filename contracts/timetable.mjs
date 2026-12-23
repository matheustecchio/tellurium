// Use a clean, dedicated fixture database shared with the development API.
// This case adds rows and acknowledges revisions. It never resets a database.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { checkResponse } from './validate.mjs'

const api = new URL(process.env.TEST_API_URL ?? 'http://127.0.0.1:8080/api/v1/')
assert.ok(['127.0.0.1', 'localhost', '[::1]'].includes(api.hostname), 'Use a local test API')
const root = fileURLToPath(new URL('../backend/', import.meta.url))
const binary = process.env.FIXTURE_BIN ?? resolve(root, 'target/debug/fixture')
const fixture = stage => execFileSync(binary, [stage], { cwd: root, stdio: 'inherit' })

async function request(operation, route, { method = 'GET', body, status = 200 } = {}) {
  const res = await fetch(new URL(route, api), {
    method,
    headers: body && { 'Content-Type': 'application/json' },
    body: body && JSON.stringify(body),
    redirect: 'error',
    signal: AbortSignal.timeout(10_000)
  })
  assert.equal(res.status, status, `HTTP status for ${operation}`)
  const raw = await res.text()
  const data = raw ? JSON.parse(raw) : undefined
  checkResponse(operation, status, data)
  return data
}

const route = 'stories/route-24'
const story = () => request('getStory', route)
const read = (revision, status = 204) => request('markRead', route + '/read', {
  method: 'PUT', body: { revision }, status
})
const analysis = (context, consent = true, status = 200) =>
  request('analyzeStory', route + '/analysis', {
    method: 'POST', body: { context, consent }, status
  })

await request('health', 'health')
const before = await request('listStories', 'stories')
assert.ok(!before.stories.some(s => s.id === 'route-24'), 'Use an empty fixture database')
await request('getStory', route, { status: 404 })
fixture('initial')
const first = await story()
assert.equal(first.revision, 1)
assert.equal(first.read_revision, null)
assert.equal(first.unread_count, 0)
assert.equal(first.timeline[0].new_value, '08:15')
assert.equal(Date.parse(first.event_at), Date.parse('2026-03-17T08:15:00Z'))
fixture('read-0700')
assert.equal((await story()).read_revision, 1)
console.log('07:00  Original timetable acknowledged')

fixture('duplicate')
fixture('duplicate')
const same = await story()
assert.equal(same.unread_count, 0)
assert.equal(same.source_count, 2)
assert.equal(same.sources.length, 2)
assert.deepEqual(same.timeline, first.timeline)
assert.equal(same.updated_at, first.updated_at)
console.log('19:00  Two publishers, one story, no new development')

fixture('change')
fixture('change')
fixture('initial')
await read(1)
await read(3, 400)
const updated = await story()
assert.equal(updated.unread_count, 1)
assert.equal(updated.revision, 2)
assert.equal(updated.timeline.length, 2)
const [change] = updated.timeline
assert.equal(change.previous_value, '08:15')
assert.equal(change.new_value, '08:35')
assert.equal(Date.parse(updated.event_at), Date.parse('2026-03-17T08:35:00Z'))
const source = updated.sources.find(item => item.id === change.evidence_id)
assert.ok(source?.publisher.includes('Harbour Transit'))
assert.equal(Date.parse(source.published_at), Date.parse('2026-03-16T19:05:00Z'))
assert.deepEqual(await request('getEvidence', 'evidence/' + encodeURIComponent(source.id)), source)
const { stories } = await request('listStories', 'stories')
assert.equal(stories.filter(item => item.id === 'route-24').length, 1)
assert.equal(stories.find(item => item.id === 'route-24').unread_count, 1)
console.log('19:05  One cited change, 08:15 to 08:35, despite replay and a stale read')

await analysis('I commute by bus.', false, 400)
const bus = await analysis('I commute on Route 24 and need to arrive by 09:00.')
const bike = await analysis('I cycle to work.')
assert.notEqual(bus.text, bike.text)
assert.ok(!bus.text.includes('I commute on Route 24'))
assert.ok(!bike.text.includes('I cycle to work'))
assert.deepEqual(bus.evidence_ids, bike.evidence_ids)
for (const result of [bus, bike]) {
  assert.ok(result.used_context)
  assert.ok(result.evidence_ids.includes(source.id))
}
assert.deepEqual(await story(), updated)
await read(2)
await read(1)
const seen = await story()
assert.equal(seen.unread_count, 0)
assert.equal(seen.read_revision, 2)
assert.deepEqual(seen.timeline, updated.timeline)
console.log('Consent and personalization verified. Facts and timeline unchanged.')
