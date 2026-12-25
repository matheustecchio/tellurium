// Exercise a private, disposable CI stack. Never stop an operator's local project.
import { execFileSync } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import { setTimeout as delay } from 'node:timers/promises'
import assert from 'node:assert/strict'

const project = process.env.COMPOSE_PROJECT_NAME
assert.equal(process.env.GITHUB_ACTIONS, 'true')
assert.match(project ?? '', /^tellurium-ci-\d+-\d+$/)
assert.equal(process.env.WORKER_INTERVAL_SECONDS, '60')
assert.equal(process.env.WEB_PORT, '4187')
const docker = (...args) =>
  execFileSync('docker', ['compose', '--project-name', project, ...args], {
    encoding: 'utf8',
    timeout: 150_000,
  })
const count = () =>
  Number(
    docker(
      'exec',
      '-T',
      'db',
      'psql',
      '-XAt',
      '-U',
      'postgres',
      '-d',
      'tellurium',
      '-c',
      "SELECT count(*) FROM ingestion_runs WHERE status='success'",
    ),
  )
const root = 'http://127.0.0.1:4187/api/v1/'
let session
async function api(path, status, method = 'GET', value) {
  const response = await fetch(root + path, {
    method,
    redirect: 'error',
    signal: AbortSignal.timeout(15_000),
    headers: {
      ...(session && { cookie: session }),
      ...(method !== 'GET' && { 'X-Tellurium-Client': '1', 'content-type': 'application/json' }),
    },
    body: JSON.stringify(value),
  })
  assert.equal(response.status, status, 'Unexpected API status for ' + path)
  assert.match(response.headers.get('cache-control') ?? '', /no-store/)
  const cookie = response.headers.get('set-cookie')
  if (cookie) {
    assert.ok(/HttpOnly/i.test(cookie) && /SameSite=Lax/i.test(cookie), 'Missing session safeguards')
    session = cookie.split(';')[0]
  }
  if (status !== 204) return response.json()
}
await api('auth/register', 201, 'POST', {
  email: randomUUID() + '@example.test',
  password: randomUUID(),
  display_name: 'Compose reader',
  locale: 'pt-BR',
  theme: 'dark',
})
const path = 'stories/route-24'
const before = await api(path, 200)
await api(path + '/read', 204, 'PUT', { revision: before.revision })
await api(path + '/bookmark', 204, 'PUT', { enabled: true })

docker('stop', 'web', 'api')
const completed = count()
assert.ok(completed >= 3)
for (let retry = 0; retry < 45 && count() < completed + 3; retry++) await delay(2000)
assert.ok(
  count() >= completed + 3,
  'The independent worker must finish another cycle while the API is stopped',
)
docker('up', '--wait', '--wait-timeout', '120', 'api', 'web')
const after = await api(path, 200)
assert.equal(after.bookmarked, true)
assert.equal(after.read_revision, before.revision)
assert.equal(after.unread_count, 0)
assert.deepEqual(after.timeline, before.timeline)
assert.deepEqual(after.sources, before.sources)
assert.equal((await api('session', 200)).user.locale, 'pt-BR')
await api('auth/logout', 204, 'POST')
console.log(
  'Scheduled intake continued without web or API. Restart preserved private state, citations and revisions.',
)
