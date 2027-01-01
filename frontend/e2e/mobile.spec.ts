import { expect, test, type Locator, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { civicFixtures, readerFixture, storyFixture } from "../src/fixtures";
import { mockApi } from "./mock-api";

test.use({
  viewport: { width: 390, height: 844 },
  isMobile: true,
  hasTouch: true,
});

const noHorizontalScroll = (page: Page) =>
  page.evaluate(() => document.documentElement.scrollWidth <= innerWidth);
const hasFocusWithin = (locator: Locator) =>
  locator.evaluate((element) => element.contains(document.activeElement));

test("rotating a touch screen keeps the story, the draft and the read state", async ({
  page,
}) => {
  const state = await mockApi(page, { signedIn: true });
  await page.goto("/stories/route-24");
  await expect
    .poll(() => state.reads.get("route-24"))
    .toBe(storyFixture.revision);
  const draft = page.locator("#analysis-context");
  await draft.fill("Fictional unsent note");
  const writes = state.writes.length;
  const menu = page.getByRole("button", { name: "Menu", exact: true });
  const signOut = page.getByRole("button", { name: "Sign out", exact: true });

  // A short landscape phone keeps the menu; its last item scrolls into reach.
  await page.setViewportSize({ width: 844, height: 390 });
  await expect(draft).toHaveValue("Fictional unsent note");
  expect(await noHorizontalScroll(page)).toBe(true);
  await menu.tap();
  await signOut.click({ trial: true });
  await menu.tap();

  // Larger phones cross the breakpoint in landscape and show the desktop rail.
  await page.setViewportSize({ width: 932, height: 430 });
  await expect(menu).toBeHidden();
  await signOut.click({ trial: true });
  expect(await noHorizontalScroll(page)).toBe(true);

  await page.setViewportSize({ width: 390, height: 844 });
  await expect(menu).toHaveAttribute("aria-expanded", "false");
  await expect(draft).toHaveValue("Fictional unsent note");
  expect(state.writes).toHaveLength(writes);
  expect(state.errors).toEqual([]);
});

for (const locale of ["en", "pt-BR"] as const) {
  test(`${locale} enlarged text in device dark mode keeps the toolbar and menu unclipped`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: 360, height: 780 });
    await page.emulateMedia({ colorScheme: "dark" });
    await mockApi(page, { signedIn: true, locale });
    await page.goto("/");
    await expect(page.locator("[data-story-id]").first()).toBeVisible();
    await page.addStyleTag({ content: "html { font-size: 200%; }" });
    const toolbar = page.locator(".app-toolbar");
    const rail = page.locator(".app-rail");
    const menu = page.getByRole("button", { name: "Menu", exact: true });
    expect(await noHorizontalScroll(page)).toBe(true);
    for (const control of await toolbar.locator("button, select, a").all())
      if (await control.isVisible())
        await expect(control).toBeInViewport({ ratio: 1 });

    await menu.tap();
    await expect(rail).toBeVisible();
    await expect
      .poll(async () => {
        const bar = (await toolbar.boundingBox())!;
        return (await rail.boundingBox())!.y - (bar.y + bar.height);
      })
      .toBeGreaterThanOrEqual(-0.5);
    for (const item of await rail.locator("a:visible, button:visible").all()) {
      await item.click({ trial: true });
      await expect(item).toBeInViewport({ ratio: 1 });
    }
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
    await menu.click({ trial: true });
  });
}

test("the mobile menu and language selector release keyboard focus", async ({
  page,
}) => {
  await mockApi(page);
  await page.goto("/");
  await expect(page.locator("[data-story-id]").first()).toBeVisible();
  const rail = page.locator(".app-rail");
  const menu = page.getByRole("button", { name: "Menu", exact: true });

  await menu.tap();
  await expect(
    rail.getByRole("link", { name: "Front page", exact: true }),
  ).toBeFocused();
  const items = await rail.locator("a:visible, button:visible").count();
  for (let step = 0; step < items && (await hasFocusWithin(rail)); step++)
    await page.keyboard.press("Tab");
  await expect(menu).toBeFocused();

  await rail.getByRole("link", { name: "Latest", exact: true }).focus();
  await page.keyboard.press("Escape");
  await expect(rail).toBeHidden();
  await expect(menu).toBeFocused();

  // System Back with the menu open leaves the page and closes the menu.
  await menu.tap();
  await rail.getByRole("link", { name: "Latest", exact: true }).tap();
  await expect(page).toHaveURL(/\/latest$/);
  await expect(rail).toBeHidden();
  await menu.tap();
  await page.goBack();
  await expect(page).toHaveURL(/\/$/);
  await expect(rail).toBeHidden();

  const language = page.getByRole("combobox", { name: "Language" });
  await language.focus();
  await language.selectOption("pt-BR");
  await expect(page.locator("html")).toHaveAttribute("lang", "pt-BR");
  const translated = page.getByRole("combobox", { name: "Idioma" });
  await translated.focus();
  await page.keyboard.press("Tab");
  await expect(translated).not.toBeFocused();
  await menu.tap();
  await expect(
    rail.getByRole("link", { name: "Primeira página", exact: true }),
  ).toBeFocused();
  await menu.tap();
  await expect(rail).toBeHidden();
});

test("offline use and sign-out leave nothing private in caches or browser storage", async ({
  page,
  context,
}) => {
  const password = "synthetic-password-marker";
  const note = "synthetic-context-marker";
  const state = await mockApi(page);
  await page.goto("/login");
  await page
    .getByLabel("Email", { exact: true })
    .fill(readerFixture.email as string);
  await page.getByLabel("Password", { exact: true }).fill(password);
  await page.getByRole("button", { name: "Sign in", exact: true }).tap();
  await expect(page).toHaveURL(/\/$/);
  await page.goto("/stories/route-24");
  await expect
    .poll(() => state.reads.get("route-24"))
    .toBe(storyFixture.revision);
  await page.locator("#analysis-context").fill(note);
  await page.locator(".analysis input[type=checkbox]").check();
  await page
    .locator(".analysis")
    .getByRole("button", { name: /analy[sz]/i })
    .last()
    .tap();
  await expect.poll(() => state.analysis.length).toBe(1);
  expect(state.analysis[0]).toMatchObject({ context: note });
  await page.waitForFunction(() => Boolean(navigator.serviceWorker.controller));

  await page.unroute("**/api/v1/**");
  await context.setOffline(true);
  await page.reload();
  await expect(page.getByText(/You’re offline/)).toBeVisible();
  await context.setOffline(false);
  await mockApi(page, { signedIn: true });
  await page.reload();
  const menu = page.getByRole("button", { name: "Menu", exact: true });
  await menu.tap();
  await page.getByRole("button", { name: "Sign out", exact: true }).tap();
  await menu.tap();
  await expect(
    page.getByRole("link", { name: "Sign in", exact: true }),
  ).toBeVisible();

  const stored = await page.evaluate(async () => {
    const paths: string[] = [];
    const contents: string[] = [
      JSON.stringify({ ...localStorage }),
      JSON.stringify({ ...sessionStorage }),
    ];
    for (const name of await caches.keys()) {
      const cache = await caches.open(name);
      for (const request of await cache.keys()) {
        paths.push(new URL(request.url).pathname);
        contents.push(request.url, await (await cache.match(request))!.text());
      }
    }
    return {
      paths,
      contents: contents.join("\n"),
      databases: (await indexedDB.databases()).map((db) => db.name),
    };
  });
  expect(stored.paths).toContain("/index.html");
  expect(stored.paths.filter((path) => path.startsWith("/api"))).toEqual([]);
  expect(stored.databases).toEqual([]);
  const title = civicFixtures("en").find(
    (story) => story.id === "route-24",
  )!.title;
  for (const secret of [
    password,
    note,
    readerFixture.email as string,
    readerFixture.display_name,
    title,
  ])
    expect(stored.contents).not.toContain(secret);
  expect(state.errors).toEqual([]);
});
