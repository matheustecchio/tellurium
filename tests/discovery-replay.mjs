import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const fixture = JSON.parse(readFileSync(new URL('../backend/fixtures/discovery-replay-v1.json', import.meta.url), 'utf8'))
const at = Date.parse(fixture.evaluated_at)

function activeReview(review) {
  return review?.state === 'approved' && Date.parse(review.reviewed_at) <= at &&
    Date.parse(review.expires_at) > at
}

function project(row, review) {
  if (!activeReview(review) || review.metadata !== true) return null
  const { id, region, category, event_day: eventDay, added_at: addedAt } = row
  return { id, region, category, eventDay, addedAt }
}

// Evaluate the permissions for an independent publisher. Dataset approval
// is never passed here. This replay performs no side effects.
function publisherPermissions(review) {
  const allowed = activeReview(review)
  return Object.fromEntries(
    ['request', 'storage', 'display', 'model'].map(name => [name, allowed && review[name] === true]),
  )
}

function median(values) {
  if (!values.length) return null
  const sorted = [...values].sort((a, b) => a - b)
  const mid = Math.floor(sorted.length / 2)
  return sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2
}

function evaluate(rows) {
  const truths = new Map(fixture.events.map(row => [row.id, row]))
  const official = new Map(fixture.official.map(row => [row.event, row.available_at]))
  const discovery = new Map()
  const ids = new Set()
  let rejected = 0
  let repeatedIds = 0
  let repeatedMatches = 0
  let correct = 0
  let falseAssociations = 0
  let review = 0
  for (const raw of [...rows].sort((left, right) => left.added_at.localeCompare(right.added_at))) {
    const row = project(raw, fixture.review[raw.policy])
    if (!row) {
      rejected++
      continue
    }
    if (ids.has(row.id)) {
      repeatedIds++
      continue
    }
    ids.add(row.id)
    const candidates = fixture.events.filter(event => event.region === row.region &&
      event.category === row.category && event.event_at.startsWith(row.eventDay))
    if (candidates.length !== 1) {
      review++
      continue
    }
    const event = candidates[0]
    if (event.id !== raw.truth) {
      falseAssociations++
      continue
    }
    correct++
    if (discovery.has(event.id)) repeatedMatches++
    else discovery.set(event.id, row.addedAt)
  }
  const coverage = key => Object.fromEntries([...new Set(fixture.events.map(event => event[key]))].sort().map(value => {
    const group = fixture.events.filter(event => event[key] === value)
    return [value, {
      events: group.length,
      official: group.filter(event => official.has(event.id)).length,
      discovery: group.filter(event => discovery.has(event.id)).length,
    }]
  }))
  const delay = (id, stamp) => (Date.parse(stamp) - Date.parse(truths.get(id).event_at)) / 60000
  const paired = [...discovery].filter(([id]) => official.has(id))
  return {
    corpus: fixture.version,
    events: fixture.events.length,
    official: official.size,
    discovery: discovery.size,
    combined: new Set([...official.keys(), ...discovery.keys()]).size,
    correct, falseAssociations, review, rejected, repeatedIds, repeatedMatches,
    medianOfficialMinutes: median([...official].map(([id, stamp]) => delay(id, stamp))),
    medianDiscoveryMinutes: median([...discovery].map(([id, stamp]) => delay(id, stamp))),
    pairedEvents: paired.length,
    pairedMinutesEarlier: median(paired.map(([id, stamp]) => delay(id, official.get(id)) - delay(id, stamp))),
    byLanguage: coverage('language'),
    byRegion: coverage('region'),
  }
}

test('discovery and publisher permissions fail closed independently', () => {
  const row = { ...fixture.discovery[0], sourceUrl: 'https://publisher.example.invalid/article' }
  for (const label of ['denied', 'missing', 'expired', 'withdrawn']) {
    const review = fixture.review[label]
    assert.equal(project(row, review), null)
    const publisher = review && { ...review, request: true, storage: true, display: true, model: true }
    assert.deepEqual(publisherPermissions(publisher), {
      request: false, storage: false, display: false, model: false,
    })
  }
  const approvedMetadata = project(row, fixture.review.approved)
  assert.ok(approvedMetadata)
  assert.deepEqual(Object.keys(approvedMetadata), ['id', 'region', 'category', 'eventDay', 'addedAt'])
  assert.deepEqual(publisherPermissions(undefined), { request: false, storage: false, display: false, model: false })
  assert.deepEqual(publisherPermissions(fixture.review.approved), {
    request: false, storage: false, display: false, model: false,
  })
  assert.deepEqual(publisherPermissions({ ...fixture.review.approved, display: true }), {
    request: false, storage: false, display: true, model: false,
  })
})

test('the frozen replay compares leads with known official reports in either arrival order', () => {
  const measured = evaluate(fixture.discovery)
  assert.deepEqual(measured, evaluate([...fixture.discovery].reverse()))
  assert.equal(measured.official, 2)
  assert.equal(measured.discovery, 3)
  assert.equal(measured.combined, 4)
  assert.equal(measured.repeatedIds, 1)
  assert.equal(measured.repeatedMatches, 1)
  assert.equal(measured.falseAssociations, 1)
  assert.equal(measured.review, 2)
  assert.equal(measured.rejected, 1)
  assert.equal(measured.pairedMinutesEarlier, 12)
  console.log(JSON.stringify(measured))
})
