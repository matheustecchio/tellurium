import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import YAML from 'yaml'

const workflow = YAML.parse(readFileSync(new URL('../.github/workflows/verify.yml', import.meta.url), 'utf8'), { uniqueKeys: true })
assert.deepEqual(workflow.permissions, { contents: 'read' })
assert.deepEqual(workflow.on.push.branches, ['main'])
assert.ok('pull_request' in workflow.on && 'workflow_dispatch' in workflow.on)
for (const job of Object.values(workflow.jobs)) {
  assert.ok(['ubuntu-latest', 'windows-latest'].includes(job['runs-on']))
  for (const step of job.steps) {
    if (step.uses) assert.match(step.uses, /^[\w-]+\/[\w-]+@[0-9a-f]{40}$/)
  }
}
assert.equal(workflow.jobs.compose.env.WORKER_INTERVAL_SECONDS, '60')
assert.ok(workflow.jobs.compose.steps.some(step => step.run?.includes('tests/compose-restart.mjs')))
assert.equal(workflow.on.workflow_dispatch.inputs.repeat_private_pwa.default, false)
const repeat = workflow.jobs.compose.steps.find(step => step.if === 'inputs.repeat_private_pwa')
assert.match(repeat?.run ?? '', /test:private --prefix tests -- --pwa-only/)
assert.equal(workflow.jobs.desktop['runs-on'], 'windows-latest')
assert.equal(workflow.jobs.desktop.if, undefined)
assert.ok(workflow.jobs.desktop.steps.some(step => step.run?.includes('build --bundles nsis -- --locked')))
const installer = workflow.jobs.desktop.steps.find(step => step.run === './tests/rehearse-windows-installer.ps1')
assert.equal(installer?.if, "github.event_name == 'workflow_dispatch' && runner.environment == 'github-hosted'")
console.log('Workflow YAML, event, permission, runner, action pin and desktop package checks passed.')
