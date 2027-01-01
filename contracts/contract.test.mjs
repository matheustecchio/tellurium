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

test('a session can represent a guest and application writes name their client', () => {
  checkResponse('getSession', 200, { user: null })
  const writes = Object.values(api.paths).flatMap(path =>
    ['post', 'put', 'delete', 'patch'].map(method => path[method]).filter(Boolean)
  )
  for (const { parameters = [], operationId } of writes) {
    // An assistant cannot send the header. Its endpoint is read-only and refuses web pages.
    if (operationId === 'callAssistantTool') continue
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

test('a story has a public number and an article always cites its sources', () => {
  const summary = {
    id: 'a', number: 1, topic: 'economy', title: 'Title', summary: 'Summary', updated_at: '2026-03-16T19:00:00Z',
    event_at: null, revision: 1, unread_count: 0, source_count: 1, read_revision: null, bookmarked: false,
    read_at: null, synthetic: true, ai_allowed: true, latest_status: 'confirmed', date_only: false
  }
  checkResponse('listStories', 200, { stories: [summary] })
  assert.throws(() => checkResponse('listStories', 200, { stories: [{ ...summary, number: 0 }] }))
  assert.throws(() => checkResponse('listStories', 200, { stories: [{ ...summary, number: undefined }] }))
  const story = { ...summary, context: 'Context', timeline: [], sources: [] }
  checkResponse('getStory', 200, story)
  const section = { heading: 'Heading', paragraphs: ['Text'], sources: ['evidence'] }
  const article = { points: ['Point'], sections: [section], unknowns: [] }
  checkResponse('getStory', 200, { ...story, article })
  assert.throws(() => checkResponse('getStory', 200, {
    ...story, article: { ...article, sections: [{ ...section, sources: [] }] }
  }))
})

test('the assistant endpoint answers with JSON-RPC', () => {
  checkResponse('callAssistantTool', 200, { jsonrpc: '2.0', id: 1, result: { tools: [] } })
  checkResponse('callAssistantTool', 400, { jsonrpc: '2.0', id: null, error: { code: -32700, message: 'Parse error' } })
  checkResponse('callAssistantTool', 403, { code: 'origin_not_allowed', message: 'Connect from an assistant' })
  assert.throws(() => checkResponse('callAssistantTool', 200, { result: {} }))
})
