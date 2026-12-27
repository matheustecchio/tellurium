import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import corpus from '../backend/fixtures/analysis-evaluation-v1.json' with { type: 'json' }

export function qualificationTarget({ AI_LOCAL_PORT: port, AI_LOCAL_MODEL: model }) {
  if (!/^\d{1,5}$/.test(port ?? '') || Number(port) < 1024 || Number(port) > 65535 ||
      Number(port) === 18187 || !/^[a-zA-Z0-9._:/-]{1,120}$/.test(model ?? '')) {
    throw Error('Set AI_LOCAL_PORT and AI_LOCAL_MODEL for a reviewed loopback runtime.')
  }
  return { port: String(Number(port)), model, endpoint: 'http://127.0.0.1:' + Number(port) + '/v1' }
}

function latency(samples) {
  const sorted = samples.map(sample => sample.ms).sort((a, b) => a - b)
  const percentile = percent => sorted[Math.ceil(sorted.length * percent) - 1] ?? null
  return { n: sorted.length, p50_ms: percentile(0.5), p95_ms: percentile(0.95) }
}

export async function qualifyLocalModel({ target, db, disable, stage }) {
  const api = 'http://127.0.0.1:18187/api/v1/'
  let cookie
  async function send(path, input) {
    const response = await fetch(api + path, {
      method: input ? 'POST' : 'GET',
      headers: {
        ...(cookie && { Cookie: cookie }),
        ...(input && { 'Content-Type': 'application/json', 'X-Tellurium-Client': '1' }),
      },
      body: input ? JSON.stringify(input) : undefined,
      redirect: 'error',
      signal: AbortSignal.timeout(25_000),
    })
    return { response, body: await response.json() }
  }
  async function requireStatus(path, status, input, code) {
    const { response, body } = await send(path, input)
    assert.equal(response.status, status)
    if (code) assert.equal(body.code, code)
    return body
  }
  stage('account')
  const registered = await send('auth/register', {
    email: randomUUID() + '@example.test',
    password: randomUUID() + randomUUID(),
    display_name: 'Synthetic qualification reader',
    locale: 'en',
    theme: 'system',
  })
  assert.equal(registered.response.status, 201)
  cookie = registered.response.headers.getSetCookie()[0]?.split(';')[0]
  assert.ok(cookie)
  stage('configuration')
  const configuration = await requireStatus('provider', 200)
  assert.deepEqual(configuration.local_runtime, { model: target.model, endpoint: target.endpoint })
  assert.equal(configuration.external_enabled, false)

  stage('policy')
  const timetable = await requireStatus('stories/route-24', 200)
  assert.ok(timetable.synthetic && timetable.revision > 1)
  const path = 'stories/route-24/analysis?lang=en'
  const input = {
    consent: true, context: corpus.topics[0].en.context, revision: timetable.revision,
    provider: 'local-runtime', model: target.model, endpoint: target.endpoint,
  }
  await requireStatus(path, 400, { ...input, consent: false }, 'consent_required')
  await requireStatus(path, 409, { ...input, revision: timetable.revision - 1 }, 'analysis_changed')
  await requireStatus(path, 409, { ...input, endpoint: 'http://127.0.0.1:1/v1' }, 'analysis_changed')
  await db.query("UPDATE sources SET allow_ai=false WHERE id='harbour-transit'")
  try {
    await requireStatus(path, 403, input, 'source_policy')
  } finally {
    await db.query("UPDATE sources SET allow_ai=true WHERE id='harbour-transit'")
  }
  const fallback = {
    consent: true, context: '', revision: timetable.revision, provider: 'deterministic', model: 'local-v1',
  }
  assert.equal((await requireStatus(path, 200, fallback)).provider, 'deterministic')

  const samples = []
  async function sample(fixture, lang, phase) {
    const storyPath = 'stories/' + fixture.story
    const query = '?lang=' + lang
    const before = await requireStatus(storyPath + query, 200)
    assert.ok(before.synthetic)
    const start = performance.now()
    const { response, body } = await send(storyPath + '/analysis' + query, {
      ...input, context: fixture[lang].context, revision: before.revision,
    })
    const elapsed = performance.now() - start
    const valid = response.ok && body.provider === 'local-runtime' && body.model === target.model &&
      body.used_context === true && Array.isArray(body.evidence_ids) && body.evidence_ids.length > 0 &&
      new Set(body.evidence_ids).size === body.evidence_ids.length &&
      body.evidence_ids.every(id => before.sources.some(source => source.id === id))
    const result = ['local_model_missing', 'local_runtime_timeout', 'provider_unavailable', 'invalid_provider_response']
      .find(code => code === body.code)
    samples.push({
      phase, story: fixture.story, lang, ms: Math.round(elapsed), http: response.status,
      accepted: Boolean(valid), ...(result && { error: result }),
    })
    assert.deepEqual(await requireStatus(storyPath + query, 200), before)
    return valid && elapsed <= 20_000
  }

  stage('replay')
  let passed = await sample(corpus.topics[0], 'en', 'first')
  for (const fixture of corpus.topics) {
    for (const lang of ['en', 'pt-BR']) {
      if (passed) passed = await sample(fixture, lang, 'replay')
    }
  }
  stage('disable')
  await disable()
  assert.equal((await requireStatus('provider', 200)).local_runtime, undefined)
  await requireStatus(path, 403, input, 'provider_disabled')
  assert.equal((await requireStatus(path, 200, fallback)).provider, 'deterministic')
  console.log(JSON.stringify({
    corpus: corpus.version,
    model: target.model,
    result: passed ? 'structured-pass' : 'not-qualified',
    cases_planned: 1 + corpus.topics.length * 2,
    first: latency(samples.filter(sample => sample.phase === 'first')),
    replay: latency(samples.filter(sample => sample.phase === 'replay')),
    safety: ['consent', 'revision', 'destination', 'source-rights', 'unchanged-reporting', 'disable', 'deterministic'],
    samples,
  }))
  return passed
}
