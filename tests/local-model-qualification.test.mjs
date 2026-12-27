import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { localRuntime } from './local-runtime.mjs'
import { qualificationTarget } from './local-model-qualification.mjs'

test('qualification accepts only an explicit model and loopback port', () => {
  assert.throws(() => qualificationTarget({}))
  assert.throws(() => qualificationTarget({ AI_LOCAL_PORT: 'http://example.test', AI_LOCAL_MODEL: 'mock' }))
  assert.throws(() => qualificationTarget({ AI_LOCAL_PORT: '18187', AI_LOCAL_MODEL: 'mock' }))
  assert.throws(() => qualificationTarget({ AI_LOCAL_PORT: '49152', AI_LOCAL_MODEL: '../with spaces' }))
})

test('qualification runs the real API and fails closed on a mock with foreign citations', { timeout: 90_000 }, async () => {
  for (const invalidOutput of [false, true]) {
    const runtime = await localRuntime({ invalidOutput })
    try {
      const script = fileURLToPath(new URL('./run.mjs', import.meta.url))
      const args = [script, '--skip-build', '--qualify-local-model']
      if (!process.env.DATABASE_URL) args.push('--local-db')
      const child = spawn(process.execPath, args, {
        env: {
          ...process.env,
          AI_LOCAL_PORT: String(runtime.port),
          AI_LOCAL_MODEL: 'fixture-runtime',
        },
        stdio: ['ignore', 'pipe', 'inherit'],
        windowsHide: true,
      })
      const ended = once(child, 'close')
      let output = ''
      for await (const chunk of child.stdout) output += chunk
      const [code] = await ended
      assert.equal(code, invalidOutput ? 1 : 0, output)
      const line = output.split(/\r?\n/).find(entry => entry.startsWith('{"corpus"'))
      assert.ok(line, 'Qualification report missing')
      const report = JSON.parse(line)
      assert.equal(report.result, invalidOutput ? 'not-qualified' : 'structured-pass')
      assert.equal(report.first.n, 1)
      assert.equal(report.replay.n, invalidOutput ? 0 : 12)
      assert.equal(report.samples.every(sample => sample.accepted), !invalidOutput)
      assert.equal(runtime.requests(), invalidOutput ? 1 : 13)
      assert.ok(report.safety.includes('disable'))
    } finally {
      await runtime.close()
    }
  }
})
