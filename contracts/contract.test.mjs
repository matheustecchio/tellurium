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
    published_at: 'yesterday', attribution: 'Fiction'
  }))
})
