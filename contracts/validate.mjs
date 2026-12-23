import { fileURLToPath } from 'node:url'
import assert from 'node:assert/strict'
import SwaggerParser from '@apidevtools/swagger-parser'
import Ajv from 'ajv'
import addFormats from 'ajv-formats'

const contract = fileURLToPath(new URL('./openapi.yaml', import.meta.url))
const api = await SwaggerParser.validate(contract, { resolve: { external: false } })
const ajv = new Ajv({ allErrors: true, strict: false })
addFormats(ajv)

// Derive the assertions from the documented operation rather than a second
// table of routes. No response payload is included in validation failures.
export function checkResponse(operation, status, data) {
  const match = Object.values(api.paths)
    .flatMap(path => Object.values(path))
    .find(value => value.operationId === operation)
  assert.ok(match, `Missing operation ${operation}`)
  const response = match.responses[status] ?? match.responses.default
  assert.ok(response, `Undocumented response ${operation} HTTP ${status}`)
  const schema = response.content?.['application/json']?.schema
  if (!schema) {
    assert.equal(data, undefined, `Expected no body for ${operation}`)
    return
  }
  assert.ok(ajv.validate(schema, data), `${operation} HTTP ${status} ${ajv.errorsText()}`)
}

export { api }
