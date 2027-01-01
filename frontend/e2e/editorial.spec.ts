import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import packageMetadata from "../package.json" with { type: "json" };
import { mockApi } from "./mock-api";
import { storyFixture } from "../src/fixtures";

test("official observations show distinct facts in compact rows", async ({
  page,
}) => {
  await mockApi(page, { signedIn: true, locale: "pt-BR" });
  const observations = [
    { id: "earthquake-fixture-one", magnitude: "M5.8", hour: "21:43" },
    { id: "earthquake-fixture-two", magnitude: "M2.7", hour: "21:40" },
  ].map(({ id, magnitude, hour }) => ({
    ...storyFixture,
    id,
    topic: "science",
    title: "Observação sísmica " + id,
    summary: "Magnitude " + magnitude,
    event_at: "2026-03-16T" + hour + ":00Z",
    ai_allowed: false,
    synthetic: false,
    source_kind: "official",
  }));
  const editorial = {
    ...observations[0],
    id: "editorial-fixture",
    title: "Contexto editorial independente",
    source_kind: "editorial",
    event_at: null,
  };
  await page.route(
    (url) => url.pathname === "/api/v1/stories",
    (route) =>
      route.fulfill({
        json: { stories: [...observations, editorial, storyFixture] },
      }),
  );
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/latest");
  await expect(
    page.getByRole("heading", { name: "Mais recentes" }),
  ).toBeVisible();
  const reports = page.locator(".story-observation");
  await expect(reports).toHaveCount(3);
  for (const [index, story] of observations.entries()) {
    const row = reports.nth(index);
    await expect(row.getByText(story.summary)).toBeVisible();
    await expect(
      row.getByText("Fonte oficial", { exact: false }),
    ).toBeVisible();
    await expect(row.locator(".observation-time time")).toHaveAttribute(
      "datetime",
      story.event_at,
    );
    await expect(row.getByRole("link", { name: story.title })).toHaveAttribute(
      "href",
      "/stories/" + story.id,
    );
    await expect(row.getByRole("img")).toHaveCount(0);
  }
  const first = await reports.first().boundingBox();
  const second = await reports.nth(1).boundingBox();
  expect(second!.y).toBeGreaterThanOrEqual(first!.y + first!.height);
  const editorialRow = page.locator('[data-story-id="editorial-fixture"]');
  await expect(
    editorialRow.getByRole("link", { name: editorial.title }),
  ).toBeVisible();
  await expect(
    editorialRow.getByText("Fonte oficial", { exact: false }),
  ).toHaveCount(0);
  await expect(
    page.locator('[data-story-id="route-24"]').getByRole("img"),
  ).toBeVisible();
  await page.setViewportSize({ width: 320, height: 800 });
  await expect(reports.last()).toBeVisible();
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(320);
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
});

for (const width of [320, 768, 1024, 1440]) {
  test(`public newspaper and original subjects at ${width}px`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 1000 });
    const state = await mockApi(page);
    await page.goto("/");
    await expect(
      page.getByRole("heading", {
        name: "Route 24 departure moves to 08:35",
        level: 1,
      }),
    ).toBeVisible();
    await expect(
      page.getByRole("heading", { name: /River observatory/ }),
    ).toBeVisible();
    expect(state.writes).toHaveLength(0);
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    ).toBe(true);
    await page.keyboard.press("Tab");
    await expect(
      page.getByRole("link", { name: "Skip to content" }),
    ).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(page.locator("#main")).toBeFocused();
    await expect(page.getByRole("link", { name: "Skip to content" })).toHaveCSS(
      "clip-path",
      "inset(50%)",
    );
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
    await page.screenshot({
      path: `test-results/public-${width}.png`,
      fullPage: true,
    });
    await page
      .getByRole("link", { name: "Read the story", exact: true })
      .click();
    await expect(
      page.getByText(
        "Sign in to keep your reading place. The complete reporting is available below.",
      ),
    ).toBeVisible();
    await page
      .locator(".timeline")
      .getByRole("button", { name: /Harbour Transit/ })
      .first()
      .click();
    await expect(page.getByText("Revised timetable bulletin")).toBeVisible();
    expect(state.writes).toHaveLength(0);
    expect(state.analysis).toHaveLength(0);
    await page.getByRole("button", { name: "Commuter", exact: true }).click();
    await page.getByRole("checkbox").check();
    await page
      .getByRole("button", { name: "Request analysis", exact: true })
      .click();
    await expect(
      page.getByText("Interpretation only. Arrival time remains unknown."),
    ).toBeVisible();
    expect(state.analysis).toHaveLength(1);
    expect(
      await page.evaluate(() => [localStorage.length, sessionStorage.length]),
    ).toEqual([0, 0]);
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
    expect(state.errors).toEqual([]);
  });
}
test("account journey: sign up, follow, search, save, read history, settings and sign out", async ({
  page,
}) => {
  const state = await mockApi(page);
  await page.goto("/signup");
  await page.getByLabel("Display name", { exact: true }).fill("Civic Reader");
  await page.getByLabel("Email", { exact: true }).fill("civic@example.invalid");
  await page
    .getByLabel("Password", { exact: true })
    .fill("synthetic test password");
  await page
    .getByRole("button", { name: "Create account", exact: true })
    .click();
  await expect(
    page.getByRole("button", { name: "Sign out", exact: true }),
  ).toBeVisible();
  await expect(page).toHaveURL("/");
  await page.goto("/topics");
  const climate = page
    .locator(".topic-row")
    .filter({ has: page.getByRole("heading", { name: "Climate" }) });
  await climate.getByRole("button", { name: "Follow", exact: true }).click();
  await expect(
    climate.getByRole("button", { name: "Following · Unfollow" }),
  ).toBeVisible();
  await page.goto("/following");
  await expect(
    page.getByRole("heading", { name: /canopy plan/i }),
  ).toBeVisible();
  expect(state.follows.has("climate")).toBe(true);
  await page.goto("/search");
  await page.getByRole("searchbox").fill("Route 24");
  await page.getByRole("button", { name: "Search", exact: true }).click();
  await expect(
    page.getByRole("heading", { name: /Route 24 departure/ }),
  ).toBeVisible();
  await expect(page).toHaveURL(/q=Route/);
  await expect(page.locator(".story-card")).toHaveCount(1);
  await page
    .locator('[data-story-id="route-24"]')
    .getByRole("button", { name: "Save story", exact: true })
    .click();
  await page.goto("/saved");
  await expect(
    page.getByRole("heading", { name: /Route 24 departure/ }),
  ).toBeVisible();
  await page
    .getByRole("link", {
      name: "Route 24 departure moves to 08:35",
      exact: true,
    })
    .click();
  await expect(page.getByText(/Reading saved/)).toBeVisible();
  await expect(
    page.getByRole("heading", { name: /what changed/i }),
  ).toBeVisible();
  await page.goto("/history");
  await expect(
    page.getByRole("heading", { name: /Route 24 departure/ }),
  ).toBeVisible();
  await page
    .getByRole("link", {
      name: "Route 24 departure moves to 08:35",
      exact: true,
    })
    .click();
  await expect(
    page.getByText("No new material developments since your last reading."),
  ).toBeVisible();
  await page.goto("/settings");
  await expect(page.getByRole("region", { name: "App updates" })).toBeVisible();
  await page.getByLabel("Display name", { exact: true }).fill("Updated Reader");
  await page
    .getByRole("combobox", { name: "Language", exact: true })
    .last()
    .selectOption("pt-BR");
  await page
    .getByRole("combobox", { name: "Theme", exact: true })
    .selectOption("dark");
  await page
    .getByRole("button", { name: "Save settings", exact: true })
    .click();
  await expect(page.locator("html")).toHaveAttribute("lang", "pt-BR");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await expect(
    page.getByRole("heading", { name: "Notas da versão" }),
  ).toBeVisible();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  await page.goto("/");
  await expect(
    page.getByRole("heading", { name: /plano de arborização/i }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Sair", exact: true }).click();
  await expect(
    page.getByRole("link", { name: "Sign in", exact: true }),
  ).toBeVisible();
  expect(
    await page.evaluate(() => [localStorage.length, sessionStorage.length]),
  ).toEqual([0, 0]);
  expect(state.errors).toEqual([]);
});
test("private provider context is an editable suggestion and credentials stay write-only", async ({
  page,
}) => {
  const state = await mockApi(page, { signedIn: true });
  await page.goto("/settings/analysis");
  await page
    .getByLabel("Saved context (optional)", { exact: true })
    .fill("I need accessible public transport.");
  await page
    .getByRole("button", { name: "Save analysis settings", exact: true })
    .click();
  await expect(
    page.getByText("Analysis settings saved.", { exact: true }),
  ).toBeVisible();
  await page.goto("/stories/route-24");
  await expect(page.getByText(/Reading saved/)).toBeVisible();
  await expect(
    page.getByRole("textbox", { name: "Your context (optional)", exact: true }),
  ).toHaveValue("");
  expect(state.analysis).toHaveLength(0);
  await page
    .getByRole("button", {
      name: "Use saved context as an editable suggestion",
      exact: true,
    })
    .click();
  await expect(page.getByRole("textbox")).toHaveValue(
    "I need accessible public transport.",
  );
  await page.getByRole("checkbox").check();
  await page
    .getByRole("button", { name: "Request analysis", exact: true })
    .click();
  await expect(
    page.getByText("Interpretation only. Arrival time remains unknown."),
  ).toBeVisible();
  await expect(page.getByRole("checkbox")).not.toBeChecked();
  await expect(page.locator('[data-action="request-analysis"]')).toBeDisabled();
  await expect(page.getByRole("textbox")).toHaveValue("");
  await page.getByRole("button", { name: "Clear", exact: true }).click();
  await expect(
    page.getByText("Interpretation only. Arrival time remains unknown."),
  ).toHaveCount(0);
  await page.goto("/settings/analysis");
  await page
    .getByRole("button", { name: "Remove key and saved context", exact: true })
    .click();
  await expect(
    page.getByText("Key and saved context removed. Local analysis restored.", {
      exact: true,
    }),
  ).toBeVisible();
  await expect(
    page.getByRole("textbox", { name: "Saved context (optional)" }),
  ).toHaveValue("");
  expect(
    await page.evaluate(() => [localStorage.length, sessionStorage.length]),
  ).toEqual([0, 0]);
  expect(state.errors).toEqual([]);
});
test("admin source controls preserve policy and source health", async ({
  page,
}) => {
  const state = await mockApi(page, { signedIn: true, admin: true });
  await page.goto("/sources");
  const civic = page.locator(".source-record").filter({
    has: page.getByRole("heading", {
      name: "Northbank Civic Desk",
      exact: true,
    }),
  });
  await civic
    .getByRole("button", { name: "Pause intake", exact: true })
    .click();
  await expect(civic.getByText("Intake paused", { exact: true })).toBeVisible();
  const pending = page.locator(".source-record").filter({
    has: page.getByRole("heading", { name: "Discovery review", exact: true }),
  });
  await expect(
    pending.getByRole("button", { name: "Enable intake", exact: true }),
  ).toBeDisabled();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  expect(state.errors).toEqual([]);
});
test("Portuguese dark mobile edition, navigation and evidence remain accessible", async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const state = await mockApi(page, { signedIn: true, locale: "pt-BR" });
  await page.goto("/");
  await expect(
    page.getByRole("heading", {
      name: "Partida da linha 24 muda para 08:35",
      level: 1,
    }),
  ).toBeVisible();
  await page.getByRole("link", { name: "Configurações", exact: true }).click();
  await page
    .getByRole("combobox", { name: "Tema", exact: true })
    .selectOption("dark");
  await page
    .getByRole("button", { name: "Salvar configurações", exact: true })
    .click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.goto("/stories/route-24");
  await expect(page.getByText(/Leitura salva/)).toBeVisible();
  await expect(
    page.getByRole("img", {
      name: "Ilustração original da linha 24 cruzando o porto; não é um mapa geográfico",
      exact: true,
    }),
  ).toBeVisible();
  await page.getByRole("button", { name: /Ver fonte/ }).click();
  await expect(page.getByText("Revised timetable bulletin")).toBeVisible();
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  await expect(
    page.getByRole("link", { name: "Histórico", exact: true }),
  ).toBeVisible();
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBe(true);
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  await page.screenshot({
    path: "test-results/portuguese-dark-mobile.png",
    fullPage: true,
  });
  expect(state.errors).toEqual([]);
});
test("installable offline shell caches assets and never caches API responses", async ({
  page,
  context,
}) => {
  await mockApi(page);
  await page.goto("/");
  await expect(
    page.getByRole("heading", { name: /Route 24 departure/, level: 1 }),
  ).toBeVisible();
  await page.evaluate(() => navigator.serviceWorker.ready);
  const manifest = await page.request.get("/manifest.webmanifest");
  expect(await manifest.json()).toMatchObject({
    id: "/",
    start_url: "/",
    scope: "/",
    display: "standalone",
    icons: expect.arrayContaining([
      expect.objectContaining({ sizes: "192x192" }),
      expect.objectContaining({ sizes: "512x512", purpose: "any" }),
      expect.objectContaining({
        src: "/icon-maskable-512.png",
        sizes: "512x512",
        purpose: "maskable",
      }),
    ]),
  });
  const urls = await page.evaluate(async () => {
    const keys = await caches.keys();
    return (
      await Promise.all(
        keys.map(async (key) =>
          (await (await caches.open(key)).keys()).map((request) => request.url),
        ),
      )
    ).flat();
  });
  expect(urls.some((url) => url.includes("/assets/"))).toBe(true);
  expect(urls.some((url) => url.includes("/api/"))).toBe(false);
  await page.unroute("**/api/v1/**");
  await context.setOffline(true);
  await page.reload();
  await expect(
    page.getByRole("link", { name: "Tellurium Beyond the headlines." }),
  ).toBeVisible();
  await expect(page.getByText(/You’re offline/)).toBeVisible();
  await expect(
    page.getByRole("heading", { name: /Route 24 departure/ }),
  ).toHaveCount(0);

  await page.getByRole("link", { name: "Settings" }).click();
  await expect(page).toHaveURL("/settings");
  const updates = page.getByRole("region", { name: "App updates" });
  await expect(
    updates.getByText(`Tellurium version ${packageMetadata.version}`),
  ).toBeVisible();
  await expect(
    updates.getByRole("heading", { name: "Release notes" }),
  ).toBeVisible();
  await expect(updates.getByText(/Follow evolving stories/)).toBeVisible();
  await expect(
    updates.getByText(
      "Desktop package updates are unavailable in the browser.",
    ),
  ).toBeVisible();
  await expect(page.getByRole("button", { name: "Save settings" })).toHaveCount(
    0,
  );
});
import { providerFixture } from "../src/fixtures";
test("login, write-only external credentials and exact disclosed consent boundary", async ({
  page,
}) => {
  const state = await mockApi(page);
  state.setProvider({
    ...providerFixture,
    external_enabled: true,
    endpoint: "https://analysis.example.invalid/v1",
  });
  await page.goto("/login");
  await page
    .getByLabel("Email", { exact: true })
    .fill("reader@example.invalid");
  await page
    .getByLabel("Password", { exact: true })
    .fill("synthetic test password");
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Sign out", exact: true }),
  ).toBeVisible();
  await page.goto("/settings/analysis");
  await page
    .getByRole("combobox", { name: "Provider", exact: true })
    .selectOption("openai-compatible");
  await page
    .getByRole("textbox", { name: "Model", exact: true })
    .fill("fixture-model");
  const input = page.getByLabel("API key (write-only)", { exact: true });
  await input.fill(["synthetic", "test", "only"].join("-"));
  await page
    .getByRole("button", { name: "Save analysis settings", exact: true })
    .click();
  await expect(
    page.getByText("Analysis settings saved.", { exact: true }),
  ).toBeVisible();
  await expect(input).toHaveValue("");
  await page.goto("/stories/route-24");
  await expect(
    page.getByText("https://analysis.example.invalid/v1", { exact: true }),
  ).toBeVisible();
  await expect(page.getByText("fixture-model", { exact: true })).toBeVisible();
  expect(state.analysis).toHaveLength(0);
  await page.getByRole("checkbox").check();
  await page
    .getByRole("button", { name: "Request analysis", exact: true })
    .click();
  await expect(
    page.getByText("Interpretation only. Arrival time remains unknown."),
  ).toBeVisible();
  await expect(page.getByRole("checkbox")).not.toBeChecked();
  await expect(page.locator('[data-action="request-analysis"]')).toBeDisabled();
  expect(state.analysis).toEqual([
    {
      context: "",
      consent: true,
      revision: 2,
      provider: "openai-compatible",
      model: "fixture-model",
      endpoint: "https://analysis.example.invalid/v1",
    },
  ]);
  expect(
    await page.evaluate(() => [localStorage.length, sessionStorage.length]),
  ).toEqual([0, 0]);
  // Signing out changes the header before the browser finishes navigating.
  await Promise.all([
    page.waitForURL("/", { waitUntil: "load" }),
    page.getByRole("button", { name: "Sign out", exact: true }).click(),
  ]);
  await expect(
    page.getByRole("link", { name: "Sign in", exact: true }),
  ).toBeVisible();
  await Promise.all([page.waitForURL("/stories/route-24"), page.goBack()]);
  await expect(
    page.getByRole("link", { name: "Sign in", exact: true }),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Sign out", exact: true }),
  ).toHaveCount(0);
  await expect(
    page.getByRole("textbox", { name: "Your context (optional)", exact: true }),
  ).toHaveValue("");
  expect(state.errors).toEqual([]);
});

test("returning readers keep the change in view while the next visit starts caught up", async ({
  page,
}) => {
  const state = await mockApi(page, { signedIn: true });
  await page.goto("/updates");
  await expect(page.locator("[data-story-id]")).toHaveCount(1);
  await page.locator('[data-story-id="route-24"] h2 a').click();
  await expect(page.locator(".read-status")).toContainText("Reading saved");
  await expect(page.locator(".changes .value-change [aria-hidden]")).toHaveText(
    "08:15 → 08:35",
  );
  await expect(page.locator(".changes .value-change .sr-only")).toHaveText(
    "Previous value 08:15. New value 08:35.",
  );
  const disclosure = page.locator(".changes .citation button");
  await disclosure.focus();
  await page.keyboard.press("Enter");
  await expect(disclosure).toHaveAttribute("aria-expanded", "true");
  await expect(page.locator(".changes .citation [role=status]")).toHaveText(
    "Source details from Harbour Transit are available.",
  );
  await expect(disclosure).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(disclosure).toHaveAttribute("aria-expanded", "false");
  await page.goto("/updates");
  await expect(page.getByText(/You're caught up/)).toBeVisible();
  await expect(page.locator("[data-story-id]")).toHaveCount(0);
  expect(state.errors).toEqual([]);
});

test("the Portuguese story reflows in forced colors and respects increased text", async ({
  page,
}) => {
  await mockApi(page, { signedIn: true, locale: "pt-BR" });
  await page.setViewportSize({ width: 320, height: 900 });
  await page.emulateMedia({
    forcedColors: "active",
    reducedMotion: "reduce",
    colorScheme: "dark",
  });
  await page.goto("/stories/route-24");
  await expect(page.locator("html")).toHaveAttribute("lang", "pt-BR");
  await expect(page.locator(".changes .value-change .sr-only")).toHaveText(
    "Valor anterior 08:15. Novo valor 08:35.",
  );
  await page.keyboard.press("Tab");
  const skip = page.getByRole("link", { name: /Pular para o conteúdo/ });
  await expect(skip).toBeFocused();
  await expect(skip).toHaveCSS("outline-style", "solid");
  await page.keyboard.press("Enter");
  await expect(page.locator("#main")).toBeFocused();
  const noHorizontalScroll = () =>
    page.evaluate(() => document.documentElement.scrollWidth <= innerWidth);
  expect(await noHorizontalScroll()).toBe(true);

  await page.setViewportSize({ width: 900, height: 900 });
  const readStatus = page.locator(".read-status");
  const textSize = () =>
    readStatus.evaluate((element) =>
      parseFloat(getComputedStyle(element).fontSize),
    );
  const original = await textSize();
  await page.addStyleTag({ content: "html { font-size: 200%; }" });
  expect(await textSize()).toBeCloseTo(original * 2);
  expect(await noHorizontalScroll()).toBe(true);
});

test("clock corrections and source estimates retain distinct accessible dates", async ({
  page,
}) => {
  await mockApi(page, { signedIn: true });
  const estimate = {
    ...storyFixture.sources[2],
    reported_event_at: "2026-03-17T08:18:00Z",
    event_timing: "estimated",
  };
  await page.route("**/api/v1/stories/route-24?*", (route) =>
    route.fulfill({
      json: {
        ...storyFixture,
        sources: [storyFixture.sources[0], storyFixture.sources[1], estimate],
        timeline: [
          {
            ...storyFixture.timeline[0],
            previous_value: "2026-03-17T08:15:00Z",
            new_value: "2026-03-17T08:35:00Z",
            time_only: true,
          },
          storyFixture.timeline[1],
        ],
      },
    }),
  );
  await page.route("**/api/v1/evidence/duplicate?*", (route) =>
    route.fulfill({ json: estimate }),
  );
  await page.goto("/stories/route-24");
  await expect(page.locator(".changes .value-change .sr-only")).toHaveText(
    /Previous value .*08:15 UTC\. New value .*08:35 UTC\./,
  );
  await page
    .locator(".story-aside")
    .getByRole("button", { name: "Northbank Bulletin" })
    .click();
  const cited = page.locator(".story-aside .source-detail");
  const reported = cited.getByText("Estimated event time", { exact: false });
  await expect(reported).toContainText("08:18 UTC");
  await expect(
    cited.locator("time[datetime='2026-03-16T18:30:00Z']"),
  ).toBeVisible();
  await expect(
    cited.locator("time[datetime='2026-03-17T08:18:00Z']"),
  ).toBeVisible();
});

test("a science reader can edit a topic-specific suggestion without sending it", async ({
  page,
}) => {
  const state = await mockApi(page);
  await page.goto("/stories/river-observatory");
  await expect(page.getByRole("button", { name: "Commuter" })).toHaveCount(0);
  await page.getByRole("button", { name: "Teacher", exact: true }).click();
  await expect(page.locator("#analysis-context")).toHaveValue(/teach science/);
  await page.getByRole("checkbox").check();
  await page.locator("#analysis-context").fill("I teach a class.");
  await expect(page.getByRole("checkbox")).not.toBeChecked();
  expect(state.analysis).toHaveLength(0);
});

test("the keyboard can choose, preview and withdraw a note excerpt", async ({
  page,
}) => {
  const state = await mockApi(page);
  await page.goto("/stories/route-24");
  const choose = page.getByRole("button", {
    name: "Choose an excerpt from a file",
  });
  const [dialog] = await Promise.all([
    page.waitForEvent("filechooser"),
    choose.press("Enter"),
  ]);
  await dialog.setFiles({
    name: "synthetic.txt",
    mimeType: "text/plain",
    buffer: Buffer.from("First note line\nUnselected second line"),
  });
  const note = page.getByRole("textbox", { name: "Note text on this device" });
  await note.press("Control+Home");
  await note.press("Shift+End");
  await page.getByRole("button", { name: "Use selected text" }).press("Enter");
  const editor = page.getByRole("textbox", { name: "Your context (optional)" });
  await expect(editor).toBeFocused();
  await expect(editor).toHaveValue("First note line");
  await expect(page.locator("#context-count")).toHaveText(
    "15 / 2000 characters",
  );
  await page.getByRole("checkbox").press("Space");
  await page.getByRole("checkbox").press("Space");
  await expect(editor).toHaveValue("");
  expect(state.analysis).toHaveLength(0);
});

test("lost settings can be revoked explicitly even when decryption fails", async ({
  page,
}) => {
  await mockApi(page, { signedIn: true });
  let revoked = 0;
  await page.route("**/api/v1/provider", async (route) => {
    if (route.request().method() === "DELETE") {
      revoked++;
      return route.fallback();
    }
    if (!revoked)
      return route.fulfill({
        status: 503,
        json: { code: "provider_unavailable", message: "Unavailable" },
      });
    return route.fallback();
  });
  await page.goto("/settings/analysis");
  const remove = page.getByRole("button", {
    name: "Remove key and saved context",
  });
  await expect(remove).toBeDisabled();
  await page.getByRole("checkbox").check();
  expect(revoked).toBe(0);
  await remove.click();
  await expect(page.locator("#profile-context")).toBeVisible();
  expect(revoked).toBe(1);
});
