import { expect, test, type Locator, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { providerFixture } from "../src/fixtures";
import { mockApi } from "./mock-api";
import { readerFixture } from "../src/fixtures";

// Keep a write pending long enough for a disabled control to lose focus.
async function slowWrites(page: Page) {
  await page.route("**/api/v1/**", async (route) => {
    if (route.request().method() !== "GET")
      await new Promise((resolve) => setTimeout(resolve, 100));
    await route.fallback();
  });
}

async function press(page: Page, control: Locator) {
  await control.focus();
  await page.keyboard.press("Enter");
}

test("a short window keeps the collapsed rail control clear of navigation", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1024, height: 420 });
  await mockApi(page, { signedIn: true });
  await page.goto("/");
  await page.getByRole("button", { name: "Collapse navigation" }).click();
  const expand = page.getByRole("button", { name: "Expand navigation" });
  await expand.click({ timeout: 2000 });
  await expect(
    page.getByRole("button", { name: "Collapse navigation" }),
  ).toBeFocused();
});

test("skip link shows where focus landed", async ({ page }) => {
  await mockApi(page);
  await page.goto("/");
  await page.keyboard.press("Tab");
  await expect(page.locator(".skip-link")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.locator("#main")).toBeFocused();
  await expect(page.locator("#main")).toHaveCSS("outline-style", "solid");
});

test("the open mobile menu closes on an outside tap or when focus moves behind it", async ({
  browser,
}) => {
  const context = await browser.newContext({
    viewport: { width: 390, height: 844 },
    hasTouch: true,
    isMobile: true,
  });
  const page = await context.newPage();
  await mockApi(page);
  await page.goto("/stories/route-24");
  await expect(page.locator(".story-header")).toBeVisible();
  const menu = page.getByRole("button", { name: "Menu", exact: true });

  await menu.tap();
  await page.touchscreen.tap(360, 400);
  await expect(menu).toHaveAttribute("aria-expanded", "false");

  await menu.tap();
  await page.locator(".back-link").focus();
  await expect(menu).toHaveAttribute("aria-expanded", "false");

  // Touch browsers zoom into focused controls with text under 16 px.
  await expect(page.locator("#header-lang")).toHaveCSS("font-size", "16px");
  await context.close();
});

test("the page title names the section or story after in-app navigation", async ({
  page,
}) => {
  await mockApi(page);
  await page.goto("/");
  await expect(page).toHaveTitle("Front page · Tellurium");
  await page.getByRole("link", { name: "Latest", exact: true }).click();
  await expect(page).toHaveTitle("Latest · Tellurium");
  await page.locator('a[href="/stories/route-24"]').click();
  await expect(page).toHaveTitle(
    "Route 24 departure moves to 08:35 · Tellurium",
  );
  await page.goBack();
  await expect(page).toHaveTitle("Latest · Tellurium");
});

test("toggles and save buttons keep keyboard focus while they write", async ({
  page,
}) => {
  const state = await mockApi(page, { signedIn: true, admin: true });
  await slowWrites(page);
  const cases: [string, () => Locator][] = [
    ["/stories/route-24", () => page.locator(".bookmark button")],
    ["/topics", () => page.locator(".topic-row button").first()],
    ["/settings", () => page.getByRole("button", { name: "Save settings" })],
    [
      "/settings/analysis",
      () => page.getByRole("button", { name: "Save analysis settings" }),
    ],
    [
      "/settings/analysis",
      () => page.getByRole("button", { name: "Remove key and saved context" }),
    ],
    ["/sources", () => page.getByRole("button", { name: /intake/ }).first()],
  ];
  for (const [path, locate] of cases) {
    await page.goto(path);
    const control = locate();
    const written = page.waitForResponse(
      (response) =>
        response.request().method() !== "GET" &&
        !response.url().endsWith("/read"),
    );
    await press(page, control);
    await written;
    await expect(control).not.toHaveAttribute("aria-disabled", "true");
    await expect(control, path).toBeFocused();
  }
  expect(state.errors).toEqual([]);
});

test("saving a new language announces the result and keeps focus", async ({
  page,
}) => {
  await mockApi(page, { signedIn: true });
  await page.goto("/settings");
  await page.locator("#locale").selectOption("pt-BR");
  await press(page, page.getByRole("button", { name: "Save settings" }));
  await expect(page.locator("html")).toHaveAttribute("lang", "pt-BR");
  await expect(
    page.getByRole("status").filter({ hasText: "Configurações salvas." }),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Salvar configurações" }),
  ).toBeFocused();
  // A change from the toolbar still reaches the settings form.
  await page.locator("#header-lang").selectOption("en");
  await expect(page.locator("#locale")).toHaveValue("en");
});

test("controls that disappear hand focus to a predictable place", async ({
  page,
}) => {
  await mockApi(page, { signedIn: true });
  await page.route(
    "**/api/v1/evidence/**",
    (route) =>
      route.fulfill({ status: 500, json: { code: "x", message: "x" } }),
    { times: 1 },
  );
  let release = () => {};
  const held = new Promise<void>((resolve) => (release = resolve));
  await page.route("**/api/v1/stories/*/analysis**", async (route) => {
    await held;
    await route.abort();
  });
  await page.goto("/stories/route-24");

  const citation = page.locator(".story-aside .citation").first();
  const source = citation.locator("button[aria-expanded]");
  await press(page, source);
  await press(page, citation.getByRole("button", { name: "Try again" }));
  await expect(citation.getByRole("status")).toHaveText(
    "Source details from Harbour Transit are available.",
  );
  await expect(source).toBeFocused();

  await page.locator(".analysis input[type=checkbox]").check();
  const request = page.locator('[data-action="request-analysis"]');
  await press(page, request);
  await press(page, page.getByRole("button", { name: "Cancel analysis" }));
  await expect(request).toBeFocused();
  release();
});

test("keyboard focus stays below the sticky toolbar", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 600 });
  await mockApi(page, { signedIn: true });
  await page.goto("/stories/route-24");
  await page.locator(".story-aside button").last().focus();
  let visited = 0;
  for (let step = 0; step < 30; step++) {
    await page.keyboard.press("Shift+Tab");
    const overlap = await page.evaluate(() => {
      const element = document.activeElement!;
      if (!element.closest("#main")) return null;
      const bar = document.querySelector(".app-toolbar")!;
      return (
        bar.getBoundingClientRect().bottom - element.getBoundingClientRect().top
      );
    });
    if (overlap === null) break;
    visited++;
    expect(overlap).toBeLessThanOrEqual(0);
  }
  expect(visited).toBeGreaterThan(5);
});

test("forced colors still show which palette is selected", async ({ page }) => {
  await page.emulateMedia({ forcedColors: "active" });
  await mockApi(page);
  await page.goto("/settings");
  const width = (pressed: boolean) =>
    page
      .locator(`.palette-grid button[aria-pressed="${pressed}"]`)
      .first()
      .evaluate((element) => getComputedStyle(element).borderTopWidth);
  expect(await width(true)).not.toBe(await width(false));
});

for (const locale of ["en", "pt-BR"] as const) {
  test(`${locale} text at 200% reflows without horizontal scrolling`, async ({
    page,
  }) => {
    const email =
      "documentationfixturewithanintentionallylonglocalpart@example.invalid";
    await page.setViewportSize({ width: 390, height: 844 });
    await mockApi(page, { signedIn: true, locale });
    await page.route("**/api/v1/session", (route) =>
      route.fulfill({
        json: {
          user: {
            ...readerFixture,
            locale,
            email,
          },
        },
      }),
    );
    await page.route("**/api/v1/account/sessions", (route) =>
      route.fulfill({ json: { sessions: [] } }),
    );
    for (const width of [390, 320]) {
      await page.setViewportSize({ width, height: 844 });
      for (const path of [
        "/stories/route-24",
        "/sources",
        "/settings",
        "/settings/security",
        "/recover",
      ]) {
        await page.goto(path);
        await expect(page.locator("#main h1")).toBeVisible();
        if (path === "/settings")
          await expect(page.getByText(email)).toBeVisible();
        await page.addStyleTag({ content: "html { font-size: 200%; }" });
        await expect
          .poll(
            () => page.evaluate(() => document.documentElement.scrollWidth),
            { message: `${path} at ${width} px`, timeout: 2000 },
          )
          .toBeLessThanOrEqual(width);
      }
    }
  });

  for (const scheme of ["dark", "forced"] as const) {
    test(`${locale} ${scheme} colors at 320 px keep landmarks and names`, async ({
      page,
    }) => {
      await page.setViewportSize({ width: 320, height: 800 });
      await page.emulateMedia(
        scheme === "dark"
          ? { colorScheme: "dark", reducedMotion: "reduce" }
          : { forcedColors: "active", reducedMotion: "reduce" },
      );
      await mockApi(page, { signedIn: true, locale });
      for (const path of [
        "/",
        "/stories/route-24",
        "/topics",
        "/settings",
        "/settings/analysis",
      ]) {
        await page.goto(path);
        await expect(page.getByRole("main")).toHaveCount(1);
        await expect(page.getByRole("banner")).toHaveCount(1);
        await expect(page.locator("#main h1")).toBeVisible();
        expect(
          await page.evaluate(() => document.documentElement.scrollWidth),
        ).toBeLessThanOrEqual(320);
        expect(
          (await new AxeBuilder({ page }).analyze()).violations,
          path,
        ).toEqual([]);
        await expect(
          page.getByRole("button", {
            name: "Menu",
            exact: true,
          }),
        ).toHaveCSS("transition-duration", "0s");
      }
    });
  }
}

test("repeated follow and save controls say what they act on", async ({
  page,
}) => {
  await mockApi(page, { signedIn: true });
  await page.goto("/topics");
  await expect(
    page.getByRole("button", { name: "Follow", exact: true }).first(),
  ).toHaveAccessibleDescription("Transport");
  await page.goto("/latest");
  await expect(
    page.getByRole("button", { name: "Save story" }).first(),
  ).toHaveAccessibleDescription("Route 24 departure moves to 08:35");
  await page.goto("/");
  await expect(
    page.locator(".lead").getByRole("button", { name: "Save story" }),
  ).toHaveAccessibleDescription("Route 24 departure moves to 08:35");
  await page.goto("/stories/route-24");
  await expect(
    page.getByRole("button", { name: "Save story" }),
  ).toHaveAccessibleDescription("Route 24 departure moves to 08:35");
});

test("switching analysis provider or entering a code keeps a focus target", async ({
  page,
}) => {
  const state = await mockApi(page, { signedIn: true });
  state.setProvider({
    ...providerFixture,
    provider: "openai-compatible",
    model: "synthetic-model",
    has_key: true,
    external_enabled: true,
    endpoint: "https://analysis.example.invalid/v1",
  });
  await page.goto("/stories/route-24");
  const request = page.locator('[data-action="request-analysis"]');
  for (const name of [
    "Use analysis on this server",
    "Use configured provider",
  ]) {
    await press(page, page.getByRole("button", { name }));
    await expect(request).toBeFocused();
  }
  await page.goto("/recover");
  await press(
    page,
    page.getByRole("button", { name: "I already have a code" }),
  );
  await expect(page.getByLabel("Contact code")).toBeFocused();
});
