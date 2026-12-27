import assert from 'node:assert/strict'
import test from 'node:test'
import { api, checkResponse } from './validate.mjs'

test('every API operation has a stable, unique name', () => {
  const ids = new Set()
  for (const [path, methods] of Object.entries(api.paths)) {
    for (const [method, operation] of Object.entries(methods)) {
      if (method === 'parameters') continue
      assert.ok(operation.operationId, `${method} ${path}`)
      assert.equal(ids.has(operation.operationId), false, operation.operationId)
      ids.add(operation.operationId)
    }
  }
})

test('responses require publication metadata, valid dates and revision numbers', () => {
  checkResponse('listStories', 200, { stories: [] })
  checkResponse('markRead', 204)
  checkResponse('getStory', 404, { code: 'not_found', message: 'Story not found' })
  assert.throws(() => checkResponse('getStory', 200, { title: 'Uncited' }))
  assert.throws(() => checkResponse('listStories', 200, { stories: [{}] }))
  assert.throws(() => checkResponse('getEvidence', 200, {
    id: 'a', publisher: 'Transit', title: 'Timetable', url: '/api/v1/evidence/a',
    published_at: 'yesterday', attribution: 'Fiction', date_only: false, observation: null
  }))
})

test('credentials are write-only and the session can represent a guest', () => {
  checkResponse('getSession', 200, { user: null })
  const settings = {
    provider: 'deterministic', model: 'local-v1', has_key: false, context: '',
    endpoint: null, storage_available: false, external_enabled: false
  }
  checkResponse('getProvider', 200, settings)
  checkResponse('getProvider', 200, {
    ...settings, local_runtime: { model: 'fixture', endpoint: 'http://127.0.0.1:11434/v1' }
  })
  assert.throws(() => checkResponse('getProvider', 200, {
    ...settings, local_runtime: { model: 'fixture' }
  }))
  assert.throws(() => checkResponse('getProvider', 200, { ...settings, api_key: 'unexpected' }))
  const writes = Object.values(api.paths).flatMap(path =>
    ['post', 'put', 'delete', 'patch'].map(method => path[method]).filter(Boolean)
  )
  for (const { parameters, operationId } of writes) {
    assert.ok(parameters.some(p => p.required && p.name === 'X-Tellurium-Client'), operationId)
  }
})

test('evidence can distinguish an estimated event clock from publication', () => {
  const legacy = {
    id: 'a', publisher: 'Transit', title: 'Estimated clock', url: '/api/v1/evidence/a',
    published_at: '2026-03-16T19:00:00Z', attribution: 'Fiction', date_only: false, observation: null
  }
  checkResponse('getEvidence', 200, legacy)
  const estimate = { ...legacy, reported_event_at: '2026-03-17T08:18:00Z', event_timing: 'estimated' }
  checkResponse('getEvidence', 200, estimate)
  assert.throws(() => checkResponse('getEvidence', 200, { ...estimate, event_timing: 'certain' }))
  assert.throws(() => checkResponse('getEvidence', 200, { ...estimate, reported_event_at: 'tomorrow' }))
})
