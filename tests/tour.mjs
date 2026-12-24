// An opt-in walkthrough of the same binaries and disposable schema as CI.
// Never add a development-only API endpoint or allow a reader to change a clock.
import { chromium, expect } from '@playwright/test'
import { randomUUID } from 'node:crypto'
import { createInterface } from 'node:readline/promises'

export async function tour({ runFixture, runWorker, automatic }) {
  const consoleInput = automatic ? null : createInterface({ input: process.stdin, output: process.stdout })
  const browser = await chromium.launch({ headless: automatic })
  const context = await browser.newContext({ baseURL: 'http://127.0.0.1:4187', timezoneId: 'UTC' })
  const page = await context.newPage()
  const route = '/stories/route-24'
  const story = async () => (await context.request.get('/api/v1' + route)).json()
  async function pause(message) {
    console.log(message)
    if (consoleInput) await consoleInput.question('Press Enter to continue. ')
  }
  try {
    const registered = await context.request.post('/api/v1/auth/register', {
      headers: { 'X-Tellurium-Client': '1' },
      maxRedirects: 0,
      data: {
        display_name: 'Sample reader',
        email: randomUUID() + '@example.test',
        password: randomUUID(),
        locale: 'en',
        theme: 'light',
      },
    })
    expect(registered.status()).toBe(201)
    const { id } = await registered.json()
    await runFixture('read-0700', id)
    const initial = await story()
    expect(Date.parse(initial.read_at)).toBe(Date.parse('2026-03-16T07:00:00Z'))
    await page.goto('/history')
    await expect(page.locator('[data-story-id="route-24"]')).toContainText('08:15')
    await pause('07:00  Route 24 is in your history. The first departure was 08:15.')

    await runFixture('duplicate')
    await page.goto('/updates')
    await expect(page.getByText(/You.re caught up/)).toBeVisible()
    expect((await story()).sources).toHaveLength(2)
    await pause('19:00  Two publishers now confirm 08:15. Nothing new appears under What changed.')

    await runFixture('change')
    await page.reload()
    await expect(page.locator('[data-story-id]')).toHaveCount(1)
    await pause(
      '19:05  Harbour Transit changed one fact. Look at the update count. Leave the story closed until the next step.',
    )

    await page.goto(route)
    const change = page.locator('.changes')
    await expect(change.locator('.value-change')).toHaveText('08:15 → 08:35')
    await change.locator('.citation button').click()
    await expect(change.locator('.source-detail')).toContainText('Harbour Transit')
    await pause(
      'Inspect the bulletin. Below the timeline you can compare Commuter and Cyclist or edit a sample. Analysis is local and requires your consent. Use invented details only.',
    )

    await runWorker()
    await page.goto('/')
    await expect(page.locator('[data-story-id]')).toHaveCount(6)
    expect((await story()).unread_count).toBe(0)
    await pause(
      'The fixture worker has populated all six topics. Explore the edition. Pressing Enter ends the tour and removes the test schema.',
    )
  } finally {
    consoleInput?.close()
    await browser.close()
  }
}
