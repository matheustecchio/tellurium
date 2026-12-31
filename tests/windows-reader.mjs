// Test the actual release executable only against the integration runner's
// disposable schema, with a separate WebView2 test profile and process environment.
import { spawn } from 'node:child_process'
import { chromium, expect, request } from '@playwright/test'
import { once } from 'node:events'
import { randomUUID } from 'node:crypto'
import { resolve, join, dirname, basename } from 'node:path'
import { mkdtempSync, mkdirSync, realpathSync } from 'node:fs'
import { rm } from 'node:fs/promises'
import { createServer } from 'node:net'
import { setTimeout as delay } from 'node:timers/promises'
import assert from 'node:assert/strict'
import { fileURLToPath } from 'node:url'
import readerPackage from '../frontend/package.json' with { type: 'json' }

const root = fileURLToPath(new URL('../', import.meta.url))
const api = 'http://127.0.0.1:18187'
if (
  process.platform !== 'win32' ||
  process.env.TEST_API_URL !== api + '/api/v1/' ||
  !process.env.TELLURIUM_TEST_DESKTOP
)
  throw Error('Run npm test -- --desktop on the Windows integration checkout')
async function run() {
  const app = resolve(root, 'desktop/src-tauri/target/release/tellurium-desktop.exe')
  const user = {
    display_name: 'Test Reader',
    email: randomUUID() + '@example.test',
    password: randomUUID(),
    locale: 'en',
    theme: 'system',
  }
  const web = await request.newContext({
    baseURL: api,
    maxRedirects: 0,
    extraHTTPHeaders: { 'X-Tellurium-Client': '1' },
  })
  const register = await web.post('/api/v1/auth/register', { data: user })
  assert.equal(register.status(), 201)
  const browserUser = async () => (await (await web.get('/api/v1/session')).json()).user
  assert.ok((await browserUser()).id)
  const work = join(root, '.local')
  mkdirSync(work, { recursive: true })
  const profile = mkdtempSync(join(work, 'webview-'))
  const env = Object.fromEntries(
    Object.entries(process.env).filter(([name]) =>
      /^(SystemRoot|SYSTEMDRIVE|WINDIR|TEMP|TMP|Path|LOCALAPPDATA|APPDATA|ProgramFiles.*|USERPROFILE|COMSPEC|PATHEXT|USERNAME|HOMEDRIVE|HOMEPATH|ProgramData|PROCESSOR_ARCHITECTURE)$/i.test(
        name,
      ),
    ),
  )
  Object.assign(env, {
    TELLURIUM_API_ORIGIN: api,
    WEBVIEW2_USER_DATA_FOLDER: profile,
  })
  let proc,
    browser,
    p,
    stage = 'startup'
  async function launch() {
    const socket = createServer().listen(0, '127.0.0.1')
    await once(socket, 'listening')
    const port = socket.address().port
    await new Promise((resolve) => socket.close(resolve))
    const addr = 'http://127.0.0.1:' + port
    env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS =
      '--remote-debugging-address=127.0.0.1 --remote-debugging-port=' +
      port +
      ' --disable-background-networking --disable-sync --no-first-run'
    proc = spawn(app, [], { cwd: root, env, windowsHide: true, stdio: 'ignore' })
    proc.on('error', () => {})
    for (let i = 0; i < 140; i++) {
      if (!proc.pid || proc.exitCode != null) throw Error('App exited ' + proc.exitCode)
      try {
        if ((await fetch(addr + '/json/version', { signal: AbortSignal.timeout(600) })).ok) break
      } catch {}
      await delay(250)
    }
    browser = await chromium.connectOverCDP(addr, { timeout: 10000 })
    for (let i = 0; i < 100 && !p; i++) {
      p = browser
        .contexts()
        .flatMap((c) => c.pages())
        .find((item) => item.url().startsWith('http://tauri.localhost/'))
      if (!p) await delay(200)
    }
    if (!p) throw Error('Packaged page did not start')
    p.setDefaultTimeout(12000)
  }
  async function closeWindow() {
    await browser?.close().catch(() => {})
    browser = undefined
    p = undefined
    if (proc?.pid && proc.exitCode === null) {
      const exited = once(proc, 'exit')
      // The WebView2 process owns the profile lock until the entire test window closes.
      const terminate = spawn('taskkill.exe', ['/T', '/F', '/PID', String(proc.pid)], {
        stdio: 'ignore',
        windowsHide: true,
      })
      if ((await once(terminate, 'exit').catch(() => [1]))[0] !== 0 && proc.exitCode === null) {
        proc.kill()
      }
      await exited
    }
  }
  try {
    await launch()
    const network = []
    p.on('request', (req) => {
      if (/^https?:/.test(req.url()) && !/^http:\/\/(tauri|ipc)\.localhost\//.test(req.url()))
        network.push('unexpected request')
    })
    const check = async (path) => {
      await p.goto('http://tauri.localhost' + path)
      await p.locator('main').waitFor()
    }
    const btn = (name) => p.getByRole('button', { name, exact: true })
    stage = 'edition'
    await expect(p.locator('[data-story-id]')).toHaveCount(6, { timeout: 15000 })
    await p.evaluate(() => document.fonts.ready)
    await expect(p.locator('.lead-main img')).toHaveJSProperty('complete', true)
    await p.getByRole('link', { name: 'Sign in', exact: true }).click()
    stage = 'login'
    await p.locator('#email').fill(user.email)
    await p.locator('#password').fill(user.password)
    await p.locator('form button.primary').click()
    await expect(btn('Sign out')).toBeVisible({ timeout: 15000 })
    await check('/topics')
    stage = 'follow'
    await p.locator('[data-topic-id="transport"] button').click()
    await expect(btn('Following · Unfollow')).toBeVisible()
    await check('/')
    await expect(p.locator('.lead')).toHaveAttribute('data-story-id', 'route-24')
    stage = 'search'
    await check('/search')
    await p.locator('#search-q').fill('Route 24')
    await p.locator('.search-form button').click()
    await expect(p.locator('[data-story-id]')).toHaveCount(1)
    await p.locator('[data-story-id="route-24"] h2 a').click()
    stage = 'read'
    await expect(p.locator('.read-status')).toContainText('Reading saved')
    await p.locator('.story-toolbar button').click()
    await expect(p.locator('.story-toolbar button')).toHaveAttribute('aria-pressed', 'true')
    const report = await (await web.get('/api/v1/stories/route-24')).json()
    assert.equal(report.bookmarked, true)
    assert.equal(report.read_revision, report.revision)
    stage = 'analysis'
    const [chooser] = await Promise.all([
      p.waitForEvent('filechooser'),
      btn('Choose an excerpt from a file').press('Enter'),
    ])
    await chooser.setFiles({
      name: 'synthetic.md',
      mimeType: 'text/markdown',
      buffer: Buffer.from('---\nprivate: metadata\n---\nI commute on Route 24 and need to arrive by 09:00.\n[[unselected-note]]'),
    })
    const note = p.locator('#analysis-note-selection')
    await expect(note).toHaveValue('I commute on Route 24 and need to arrive by 09:00.')
    await note.press('Control+a')
    await btn('Use selected text').press('Enter')
    await expect(p.locator('#analysis-context')).toBeFocused()
    const requestWithKeyboard = async (label, ready) => {
      const consent = p.locator('.analysis input[type=checkbox]')
      await consent.focus()
      await p.keyboard.press('Space')
      await expect(consent).toBeChecked()
      await p.keyboard.press('Tab')
      await expect(btn(label)).toBeFocused()
      await p.keyboard.press('Enter')
      await expect(p.locator('.analysis > [role=status]')).toHaveText(ready)
      await expect(btn(label)).toBeFocused()
      await expect(btn(label)).toBeDisabled()
    }
    await requestWithKeyboard('Request analysis', 'Interpretation ready. Sending again requires new consent.')
    await expect(p.locator('.analysis-result')).toContainText('20 minutes')
    await expect(p.locator('.analysis-result')).toContainText('Generated interpretation')
    await p.locator('.analysis-result').getByRole('button', { name: 'Analysis evidence' }).first().click()
    await expect(p.locator('.analysis-result .source-detail')).toContainText('Harbour Transit')
    assert.deepEqual(await (await web.get('/api/v1/stories/route-24')).json(), report)
    await expect(p.getByRole('checkbox')).not.toBeChecked()
    await expect(p.locator('#analysis-context')).toHaveValue('')
    await expect(btn('Request analysis')).toBeDisabled()
    await check('/settings/analysis')
    await expect(p.locator('#profile-context')).toHaveValue('')
    stage = 'preferences'
    await check('/settings')
    const appUpdates = p.getByRole('region', { name: 'App updates' })
    await expect(appUpdates).toContainText(`Tellurium version ${readerPackage.version}`)
    await expect(appUpdates).toContainText('Update checks and installation are disabled in this desktop build.')
    await expect(appUpdates.getByRole('button')).toHaveCount(0)
    assert.deepEqual(await p.evaluate(() =>
      window.__TAURI__.core.invoke('desktop_update', { action: { kind: 'status' } }),
    ), { status: 'disabled', channel: null })
    await expect(p.getByRole('link', { name: 'Personal RSS' })).toHaveCount(0)
    await p.locator('#locale').selectOption('pt-BR')
    await p.locator('#theme').selectOption('dark')
    await p.locator('#reader-accent').selectOption('indigo')
    await p.locator('#reading-font').selectOption('serif')
    await p.locator('#panel-corners').selectOption('square')
    await expect(p.locator('.appearance-preview')).toHaveAttribute('data-scheme', 'dark')
    await expect(p.locator('.appearance-preview')).toHaveCSS('border-radius', '0px')
    await btn('Save settings').click()
    await expect(p.locator('html')).toHaveAttribute('lang', 'pt-BR')
    assert.equal((await browserUser()).locale, 'pt-BR')
    await check('/settings')
    await expect(p.locator('#reader-accent')).toHaveValue('indigo')
    await expect(p.locator('#reading-font')).toHaveValue('serif')
    await expect(p.locator('#panel-corners')).toHaveValue('square')
    await check('/saved')
    await expect(p.locator('[data-story-id="route-24"]')).toBeVisible()
    stage = 'Portuguese interpretation and evidence'
    await check('/stories/route-24')
    await requestWithKeyboard('Solicitar análise', 'Interpretação pronta. Um novo envio exige nova autorização.')
    await expect(p.locator('.analysis-result')).toContainText('Interpretação gerada')
    await p.locator('.analysis-result').getByRole('button', { name: 'Evidências da análise' }).first().click()
    await expect(p.locator('.analysis-result .source-detail')).toContainText('Harbour Transit')
    stage = 'disputed reporting and source keyboard order'
    await check('/stories/river-archive')
    await expect(p.locator('.timeline li').first()).toContainText('Contestado')
    const citations = p.locator('.story-aside .citation button')
    await expect(citations.nth(1)).toBeVisible()
    await citations.first().focus()
    await p.keyboard.press('Enter')
    await expect(citations.first()).toHaveAttribute('aria-expanded', 'true')
    await expect(p.locator('.story-aside .citation [role=status]').first()).toContainText('Detalhes da fonte')
    await expect(citations.first()).toBeFocused()
    stage = 'native session review'
    await check('/settings/security')
    await expect(p.getByRole('heading', { name: 'Segurança da conta' })).toBeVisible()
    await expect(p.getByText('Esta sessão', { exact: false })).toBeVisible()
    await check('/sources')
    stage = 'native source policy'
    const discovery = p.locator('[data-source-id="gdelt"]')
    await expect(discovery).toBeVisible()
    await expect(discovery.locator('.source-links a')).toHaveCount(0)
    await expect(discovery.locator('.source-links')).toContainText('gdeltproject.org')
    await expect(p.locator('[data-source-id="usgs"] .source-links a')).toHaveCount(2)
    stage = 'native query validation'
    assert.equal(
      await p.evaluate(async () => {
        try {
          await window.__TAURI__.core.invoke('api_request', {
            method: 'GET',
            path: '/api/v1/session?lang=en',
            body: null,
          })
          return false
        } catch {
          return true
        }
      }),
      true,
    )
    stage = 'privacy'
    assert.deepEqual(await p.evaluate(() => Object.keys(localStorage)), [
      'tellurium.appearance.reader',
    ])
    assert.deepEqual(await p.evaluate(() => JSON.parse(localStorage.getItem('tellurium.appearance.reader'))), {
      accent: 'indigo',
      font: 'serif',
      corners: 'square',
    })
    assert.equal(await p.evaluate(() => sessionStorage.length), 0)
    assert.equal(
      (await p.context().cookies()).some((c) => c.name === 'tellurium_session'),
      false,
    )
    assert.equal(
      await p.evaluate(async () =>
        navigator.serviceWorker ? (await navigator.serviceWorker.getRegistrations()).length : 0,
      ),
      0,
    )
    assert.equal(
      await p.evaluate(async () => {
        try {
          await window.__TAURI__.core.invoke('open_external', { url: 'http://127.0.0.1:1/' })
          return false
        } catch {
          return true
        }
      }),
      true,
    )
    await check('/stories/route-24')
    await p.locator('#analysis-context').fill('Synthetic context for logout')
    await btn('Sair').click()
    await expect(p.getByRole('link', { name: 'Sign in', exact: true })).toBeVisible()
    await check('/stories/route-24')
    await expect(p.locator('#analysis-context')).toHaveValue('')
    await expect(p.locator('.analysis-result')).toHaveCount(0)
    assert.ok((await browserUser()).id)
    assert.deepEqual(network, [])
    stage = 'sign in again before restart'
    await p.getByRole('link', { name: 'Sign in', exact: true }).click()
    await p.locator('#email').fill(user.email)
    await p.locator('#password').fill(user.password)
    await p.locator('form button.primary').click()
    await expect(btn('Sair')).toBeVisible()
    stage = 'close signed-in process'
    await closeWindow()
    stage = 'launch new process with the same profile'
    await launch()
    stage = 'verify guest after restart'
    await expect(p.getByRole('link', { name: 'Sign in', exact: true })).toBeVisible()
    await expect(btn('Sign out')).toHaveCount(0)
    assert.ok((await browserUser()).id)
    console.log(
      'Packaged reader passed. Reader state, consent, localized reporting, source permissions, logout and session clearance on restart.',
    )
  } catch {
    throw Error('Windows reader assertion failed during ' + stage)
  } finally {
    await web.dispose()
    await closeWindow()
    const target = realpathSync(profile)
    if (dirname(target) !== realpathSync(work) || !/^webview-[a-zA-Z0-9]+$/.test(basename(target)))
      throw Error('Unexpected test profile path')
    await rm(target, { recursive: true, maxRetries: 10, retryDelay: 300 })
  }
}

await run()
