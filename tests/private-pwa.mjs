import assert from 'node:assert/strict'
import { chromium, expect } from '@playwright/test'

// Report only fixed stage identifiers. The caller deliberately omits browser errors.
export async function verifyPrivatePwa({ origin, pin, stage, timeout = 20_000 }) {
  const { hostname } = new URL(origin)
  const story = origin + '/stories/route-24'
  const worker = origin + '/sw.js'
  stage('pwa.browser')
  const browser = await chromium.launch({
    timeout,
    args: [
      '--no-proxy-server',
      '--host-resolver-rules=MAP ' + hostname + ' 127.0.0.1',
      '--ignore-certificate-errors-spki-list=' + pin,
    ],
  })
  try {
    const context = await browser.newContext()
    const page = await context.newPage()
    let offOrigin = false
    context.on('request', (req) => {
      const target = new URL(req.url())
      if (target.protocol === 'http:' || (target.protocol === 'https:' && target.origin !== origin))
        offOrigin = true
    })

    stage('pwa.secure-document')
    const document = await page.goto(story, { waitUntil: 'domcontentloaded', timeout })
    assert.ok(document?.ok())
    assert.equal(page.url(), story)
    assert.ok(await page.evaluate(() => window.isSecureContext && 'serviceWorker' in navigator))

    stage('pwa.online-story')
    await page.locator('.story-header').waitFor({ timeout })

    stage('pwa.worker-registration')
    // Await the boolean returned by getRegistration. waitForFunction can
    // treat the asynchronous predicate's Promise as a truthy value.
    const poll = { timeout, intervals: [100] }
    await expect.poll(() => page.evaluate(async (scope) =>
      (await navigator.serviceWorker.getRegistration())?.scope === scope, origin + '/'), poll).toBe(true)
    stage('pwa.worker-activation')
    await expect.poll(() => page.evaluate(async (script) => {
      const worker = (await navigator.serviceWorker.getRegistration())?.active
      return worker?.scriptURL === script && worker.state === 'activated'
    }, worker), poll).toBe(true)

    // The production worker claims its clients during activation. Keep the
    // original document while observing the separate controller transition.
    stage('pwa.worker-controller')
    await page.waitForFunction(
      (script) => navigator.serviceWorker.controller?.scriptURL === script,
      worker,
      { timeout, polling: 100 },
    )

    stage('pwa.cache-isolation')
    assert.ok(await page.evaluate(async () => {
      let shell = false
      for (const name of await caches.keys()) {
        const cache = await caches.open(name)
        const paths = (await cache.keys()).map(req => new URL(req.url).pathname)
        if (paths.some(path => path === '/api' || path.startsWith('/api/'))) return false
        if (name.startsWith('tellurium-shell-') && paths.includes('/index.html')) shell = true
      }
      return shell
    }))

    stage('pwa.offline-navigation')
    await context.setOffline(true)
    const offline = await page.goto(story, { waitUntil: 'domcontentloaded', timeout })
    assert.ok(offline?.ok() && offline.fromServiceWorker())
    assert.equal(page.url(), story)
    await page.locator('main .notice[role="alert"]').waitFor({ timeout })
    assert.equal(await page.locator('.story-header').count(), 0)

    stage('pwa.same-origin')
    assert.equal(offOrigin, false)
  } finally {
    await browser.close()
  }
}
