// An opt-in walkthrough of the same binaries and disposable schema as CI.
// Never add a development-only API endpoint or allow a reader to change a clock.
import { chromium, expect } from '@playwright/test'
import { randomUUID } from 'node:crypto'
import { createInterface } from 'node:readline/promises'

export async function tour({ runFixture, runWorker, automatic, portuguese }) {
  const locale = portuguese ? 'pt-BR' : 'en'
  const consoleInput = automatic ? null : createInterface({ input: process.stdin, output: process.stdout })
  const browser = await chromium.launch({ headless: automatic })
  const context = await browser.newContext({ baseURL: 'http://127.0.0.1:4187', timezoneId: 'UTC', locale })
  const page = await context.newPage()
  const route = '/stories/route-24'
  const story = async () => (await context.request.get('/api/v1' + route)).json()
  async function pause(english, brazilian) {
    console.log(portuguese ? brazilian : english)
    if (consoleInput) await consoleInput.question(portuguese ? 'Pressione Enter para continuar. ' : 'Press Enter to continue. ')
  }
  try {
    const registered = await context.request.post('/api/v1/auth/register', {
      headers: { 'X-Tellurium-Client': '1' },
      maxRedirects: 0,
      data: {
        display_name: portuguese ? 'Leitor de exemplo' : 'Sample reader',
        email: randomUUID() + '@example.test',
        password: randomUUID(),
        locale,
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
    await expect(page.locator('html')).toHaveAttribute('lang', locale)
    await pause(
      '07:00  Route 24 is in your history. The first departure was 08:15.',
      '07:00  A linha 24 está no seu histórico. A partida estava prevista para as 08:15.',
    )

    await runFixture('duplicate')
    await page.goto('/updates')
    await expect(page.getByText(portuguese ? /Está tudo em dia/ : /You.re caught up/)).toBeVisible()
    expect((await story()).sources).toHaveLength(2)
    await pause(
      '19:00  Two publishers now confirm 08:15. Nothing new appears under What changed.',
      '19:00  Duas fontes confirmam a partida das 08:15. A seção “O que mudou” continua vazia.',
    )

    await runFixture('change')
    await page.reload()
    await expect(page.locator('[data-story-id]')).toHaveCount(1)
    await pause(
      '19:05  Harbour Transit changed one fact. Look at the update count. Leave the story closed until the next step.',
      '19:05  A Harbour Transit mudou o horário. Veja o contador de novidades e aguarde a próxima etapa para abrir a história.',
    )

    await page.goto(route)
    const change = page.locator('.changes')
    await expect(change.locator('.value-change [aria-hidden]')).toHaveText('08:15 → 08:35')
    await change.locator('.citation button').click()
    await expect(change.locator('.source-detail')).toContainText('Harbour Transit')
    await pause(
      'Inspect the bulletin. Below the timeline you can compare Commuter and Cyclist or edit a sample. Analysis is local and requires your consent. Use invented details only.',
      'Confira o boletim. Abaixo da linha do tempo, compare Passageiro e Ciclista ou edite um exemplo. A análise é local e exige sua autorização. Use apenas dados fictícios.',
    )

    await runWorker()
    await page.goto('/')
    await expect(page.locator('[data-story-id]')).toHaveCount(6)
    expect((await story()).unread_count).toBe(0)
    await pause(
      'The fixture worker has populated all six topics. Explore the edition. Pressing Enter ends the tour and removes the test schema.',
      'A primeira página tem seis temas. Explore a edição. Pressione Enter para encerrar o passeio e remover os dados temporários.',
    )
  } finally {
    consoleInput?.close()
    await browser.close()
  }
}
