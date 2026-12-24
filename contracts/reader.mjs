// Use a disposable database shared by the API and test binaries.
// The test toggles one fixture source and restores its previous state.
import assert from 'node:assert/strict'
import { account, client, runBinary } from './local-client.mjs'

const alice = client()
const bob = client()
const guest = client()
const a = account()
const b = account()
const signup = (reader, body) => reader('register', 'auth/register', { method: 'POST', body, status: 201 })
const toggle = (reader, operation, path, enabled = true, status = 204) =>
  reader(operation, path, { method: 'PUT', body: { enabled }, status })
const list = async (reader, search = '') => (await reader('listStories', 'stories' + search)).stories

await guest('health', 'health')
assert.equal((await guest('getSession', 'session')).user, null)
await guest('register', 'auth/register', { method: 'POST', body: a, status: 403, clientHeader: false })
const aliceUser = await signup(alice, a)
const bobUser = await signup(bob, b)
assert.notEqual(aliceUser.id, bobUser.id)
assert.equal(aliceUser.is_admin, false)
assert.equal((await alice('getSession', 'session')).user.id, aliceUser.id)
await guest('listStories', 'stories?view=history', { status: 401 })
await guest('listStories', 'stories?view=updates', { status: 401 })

runBinary('worker', ['--once'])
const baseline = await list(guest, '?view=latest')
assert.ok(baseline.length >= 6)
assert.ok(baseline.every(story => story.synthetic))
assert.equal(new Set(baseline.map(s => s.id)).size, baseline.length)
const observatory = await guest('getStory', 'stories/night-observatory')
assert.equal(observatory.revision, 4)
assert.equal(observatory.sources.length, 6)
assert.equal(observatory.timeline[0].evidence_id, 'observatory-field-log')
assert.equal((await list(alice, '?view=updates')).length, 0)
runBinary('worker', ['--once'])
assert.deepEqual(await list(guest, '?view=latest'), baseline)
const route = 'stories/route-24'
const timetable = await alice('getStory', route)
assert.equal(timetable.timeline.length, 2)
assert.equal(timetable.sources.length, 3)
assert.equal(timetable.unread_count, 0)
assert.equal(timetable.read_revision, null)
const pt = await alice('getStory', route + '?lang=pt-BR')
assert.notEqual(pt.title, timetable.title)
assert.equal(pt.timeline[0].new_value, '08:35')
const localeTopics = (await alice('listTopics', 'topics?lang=pt-BR')).topics
assert.ok(localeTopics.some(t => t.name === 'Transporte'))
const interest = baseline.find(s => s.topic !== baseline[0].topic).topic
await toggle(alice, 'followTopic', 'topics/' + interest + '/follow')
assert.equal((await list(alice))[0].topic, interest)
assert.equal((await list(bob))[0].id, baseline[0].id)
assert.ok((await list(alice, '?view=following')).every(s => s.topic === interest))
assert.ok((await list(alice, '?q=24&topic=transport')).some(s => s.id === 'route-24'))
assert.equal((await list(alice, '?limit=1&offset=1'))[0].id, (await list(alice))[1].id)
await toggle(alice, 'bookmarkStory', route + '/bookmark')
await alice('markRead', route + '/read', { method: 'PUT', body: { revision: 2 }, status: 204 })
for (const view of ['history', 'bookmarks']) {
  assert.equal((await list(alice, '?view=' + view))[0].id, 'route-24')
  assert.equal((await list(bob, '?view=' + view)).length, 0)
}
assert.equal((await bob('getStory', route)).read_revision, null)
assert.equal((await guest('getStory', route)).bookmarked, false)
const preferences = { display_name: 'Leitora', locale: 'pt-BR', theme: 'dark' }
await alice('updateAccount', 'account', { method: 'PUT', body: preferences })
assert.equal((await alice('getSession', 'session')).user.theme, 'dark')
assert.equal((await bob('getSession', 'session')).user.locale, 'en')
console.log('Reader isolation, topic ranking, translations, bookmarks, history and replay passed.')

const registry = (await guest('listSources', 'sources')).sources
const gdelt = registry.find(s => s.id === 'gdelt')
assert.ok(gdelt && !gdelt.enabled && !gdelt.allow_storage && !gdelt.allow_display && !gdelt.allow_ai)
const synthetic = registry.find(s => s.id === 'civic-desk')
assert.ok(synthetic.last_success_at)
await toggle(bob, 'setSourceEnabled', 'sources/civic-desk', false, 403)
runBinary('admin', [a.email])
await alice('logout', 'auth/logout', { method: 'POST', status: 204 })
assert.equal((await alice('getSession', 'session')).user, null)
const signedIn = await alice('login', 'auth/login', {
  method: 'POST', body: { email: a.email, password: a.password }
})
assert.equal(signedIn.is_admin, true)
assert.equal(signedIn.locale, 'pt-BR')
try {
  await toggle(alice, 'setSourceEnabled', 'sources/civic-desk', false)
  const sources = (await alice('listSources', 'sources')).sources
  assert.ok(!sources.find(s => s.id === synthetic.id).enabled)
} finally {
  await toggle(alice, 'setSourceEnabled', 'sources/civic-desk', synthetic.enabled)
}
console.log('Administrator source pause and recovery passed. Discovery remains disabled.')

await guest('getProvider', 'provider', { status: 401 })
const info = await alice('getProvider', 'provider')
assert.equal(info.provider, 'deterministic')
assert.equal(info.external_enabled, false, 'Run with external providers disabled')
const profile = 'I cycle to work.'
if (info.storage_available) {
  const changed = await alice('updateProvider', 'provider', {
    method: 'PUT', body: { provider: 'deterministic', model: 'local-v1', context: profile }
  })
  assert.ok(changed.context === profile)
  assert.ok(!(await bob('getProvider', 'provider')).context)
}
const analyze = (params, status = 200) =>
  alice('analyzeStory', route + '/analysis', {
    method: 'POST', body: { consent: true, revision: 2, provider: 'deterministic', model: 'local-v1', ...params }, status
  })
await analyze({ context: profile, consent: false }, 400)
await analyze({ revision: 1 }, 409)
assert.equal((await analyze({})).used_context, false)
const personal = await analyze({ context: profile })
assert.ok(personal.used_context)
assert.ok(personal.evidence_ids.every(id => timetable.sources.some(source => source.id === id)))
assert.ok(!personal.text.includes(profile))
await alice('clearProvider', 'provider', { method: 'DELETE', status: 204 })
assert.ok(!(await alice('getProvider', 'provider')).context)
await alice('logout', 'auth/logout', { method: 'POST', status: 204 })
await bob('logout', 'auth/logout', { method: 'POST', status: 204 })
console.log('Private settings, opt-in context, revision checks, citations and logout passed.')
