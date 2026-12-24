import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import YAML from 'yaml'

const workflow = YAML.parse(readFileSync(new URL('../.github/workflows/verify.yml', import.meta.url), 'utf8'), { uniqueKeys: true })
assert.deepEqual(workflow.permissions, { contents: 'read' })
assert.deepEqual(workflow.on.push.branches, ['build/mvp'])
assert.ok('pull_request' in workflow.on && 'workflow_dispatch' in workflow.on)
for (const job of Object.values(workflow.jobs)) {
  assert.ok(['ubuntu-latest', 'windows-latest'].includes(job['runs-on']))
  for (const step of job.steps) {
    if (step.uses) assert.match(step.uses, /^[\w-]+\/[\w-]+@[0-9a-f]{40}$/)
  }
}
assert.equal(workflow.jobs.desktop.needs, 'desktop-readiness')
assert.ok(workflow.jobs.desktop.if.includes("outputs.ready == 'true'"))
console.log('Workflow YAML, event, permission, runner, action pin and desktop gate checks passed.')
