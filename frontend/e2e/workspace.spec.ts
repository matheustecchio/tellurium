import { readerFixture } from "../src/fixtures";
import { expect, test } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { mockApi } from "./mock-api";

test("the Gentum rail remains mounted and preserves its width choice", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await mockApi(page);
  await page.goto("/");
  const shell = page.locator(".app-shell");
  await expect(shell).toHaveAttribute("data-collapsed", "false");
  await page.getByRole("button", { name: "Collapse navigation" }).click();
  await expect(shell).toHaveAttribute("data-collapsed", "true");
  await page.evaluate(
    () => (document.body.dataset.workspaceCheck = "same-document"),
  );
  await page.getByRole("link", { name: "Latest", exact: true }).click();
  await expect(page).toHaveURL(/\/latest$/);
  await expect(page.locator("body")).toHaveAttribute(
    "data-workspace-check",
    "same-document",
  );
  await expect(
    page.getByRole("link", { name: "Latest", exact: true }),
  ).toHaveAttribute("aria-current", "page");
  await page.goBack();
  await expect(
    page.getByRole("link", { name: "Front page", exact: true }),
  ).toHaveAttribute("aria-current", "page");
  await page.reload();
  await expect(shell).toHaveAttribute("data-collapsed", "true");
});

test("the selected Gentum palettes save themselves and survive mode changes and reload", async ({
  page,
}) => {
  await mockApi(page);
  await page.goto("/settings");
  const html = page.locator("html");
  const theme = page.getByRole("combobox", { name: "Theme", exact: true });
  await theme.selectOption("dark");
  await page.getByRole("button", { name: "Midnight", exact: true }).click();
  await expect(html).toHaveAttribute("data-palette", "Midnight");
  await theme.selectOption("light");
  await page.getByRole("button", { name: "Linen", exact: true }).click();
  await expect(html).toHaveAttribute("data-palette", "Linen");
  await page.reload();
  await expect(html).toHaveAttribute("data-palette", "Linen");
  await theme.selectOption("dark");
  await expect(html).toHaveAttribute("data-palette", "Midnight");
});

test("device choices apply at once, follow system mode and can be restored", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 900 });
  await page.emulateMedia({ colorScheme: "light" });
  await mockApi(page, { signedIn: true });
  const accountWrites: unknown[] = [];
  page.on("request", (request) => {
    if (request.method() === "PATCH" && request.url().endsWith("/account"))
      accountWrites.push(request.postDataJSON());
  });
  const stored = () =>
    page.evaluate(() =>
      JSON.parse(localStorage.getItem("tellurium.appearance.reader") ?? "null"),
    );
  await page.goto("/settings");
  await page.getByLabel("Accent color").selectOption("indigo");
  await page.getByLabel("Reading font").selectOption("serif");
  await page.getByLabel("Panel corners").selectOption("square");
  await page.getByLabel("Story text size").selectOption("larger");
  await page.getByLabel("Theme", { exact: true }).selectOption("system");
  // Only the theme belongs to the account. The other choices never leave here.
  await expect.poll(() => accountWrites).toEqual([{ theme: "system" }]);
  const preview = page.getByRole("region", { name: "Appearance preview" });
  await expect(preview).toHaveAttribute("data-scheme", "light");
  await expect(preview).toHaveCSS("border-radius", "0px");
  await expect(preview.locator("p")).toHaveCSS("font-size", "21px");
  await expect(preview.getByText("Sources", { exact: true })).toHaveCSS(
    "color",
    "rgb(36, 75, 154)",
  );
  await page.emulateMedia({ colorScheme: "dark" });
  await expect(preview).toHaveAttribute("data-scheme", "dark");
  await expect(preview.getByText("Sources", { exact: true })).toHaveCSS(
    "color",
    "rgb(160, 187, 255)",
  );
  await expect(page.getByText("Settings saved.")).toBeVisible();
  // The notice leaves by itself.
  await expect(page.getByText("Settings saved.")).toHaveCount(0);
  expect(
    (await new AxeBuilder({ page }).include(".settings-paper").analyze())
      .violations,
  ).toEqual([]);
  expect(await stored()).toEqual({
    accent: "indigo",
    font: "serif",
    corners: "square",
    textSize: "larger",
  });
  await page.reload();
  await expect(page.getByLabel("Accent color")).toHaveValue("indigo");
  await expect(page.getByLabel("Reading font")).toHaveValue("serif");
  await expect(page.getByLabel("Panel corners")).toHaveValue("square");
  await page.goto("/stories/route-24");
  await expect(
    page.locator(".story-body p:not(.eyebrow, .meta, .read-status)").first(),
  ).toHaveCSS("font-family", /Georgia/);
  await expect(page.locator(".background p").first()).toHaveCSS(
    "font-size",
    "21px",
  );
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(320);

  await page.goto("/settings");
  await page
    .getByRole("button", { name: "Restore this device’s defaults" })
    .click();
  await expect(page.getByLabel("Theme", { exact: true })).toHaveValue("system");
  await expect(page.getByLabel("Accent color")).toHaveValue("palette");
  await expect(page.getByLabel("Reading font")).toHaveValue("system");
  await expect(page.getByLabel("Panel corners")).toHaveValue("classic");
  await expect(page.getByLabel("Story text size")).toHaveValue("standard");
  expect(await stored()).toBeNull();
});

test("reading switches change the lists and the story", async ({ page }) => {
  await mockApi(page);
  const flip = (name: string) => page.getByRole("switch", { name }).click();
  await page.goto("/");
  await expect(page.locator(".lead .story-number")).toBeVisible();
  await expect(page.locator(".lead img, .lead svg.route-art")).toBeVisible();
  const summary = page.locator(".latest .story-card > p").first();
  await expect(summary).toBeVisible();

  await page.goto("/settings");
  await flip("Show news ID");
  await flip("Show illustrations");
  await flip("Show summaries in lists");
  await expect(
    page.getByRole("switch", { name: "Show news ID" }),
  ).not.toBeChecked();
  await page.goto("/");
  await expect(page.locator(".lead h1")).toBeVisible();
  await expect(page.locator(".story-number")).toHaveCount(0);
  await expect(page.locator(".editorial-art, .route-art")).toHaveCount(0);
  await expect(summary).toHaveCount(0);
  await expect(page.locator(".lead .deck")).toBeVisible();
  await page.goto("/stories/route-24");
  await expect(page.locator(".story-header h1")).toBeVisible();
  await expect(page.locator(".story-number")).toHaveCount(0);
});

test("quick account changes save in order and the last choice wins", async ({
  page,
}) => {
  await mockApi(page, { signedIn: true });
  const writes: Record<string, string>[] = [];
  await page.route("**/api/v1/account", async (route) => {
    writes.push(route.request().postDataJSON());
    // The first answer is slow, so the next changes overlap it.
    if (writes.length === 1) await new Promise((done) => setTimeout(done, 600));
    await route.fallback();
  });
  await page.goto("/settings");
  await page.locator("#theme").selectOption("dark");
  await page.locator("#theme").selectOption("light");
  await page.locator("#locale").selectOption("pt-BR");
  await expect(page.getByText("Configurações salvas.")).toBeVisible();
  await expect(page.locator("#theme")).toHaveValue("light");
  expect(writes).toEqual([
    { theme: "dark" },
    { locale: "pt-BR", theme: "light" },
  ]);

  // The name waits for a pause, and an empty one is never sent.
  const name = page.getByLabel("Nome de exibição");
  await name.press("End");
  await name.pressSequentially(" Dois");
  await expect.poll(() => writes.length).toBe(3);
  expect(writes[2].display_name).toBe("Test Reader Dois");
  await name.fill("");
  await name.blur();
  await expect(name).toHaveValue("Test Reader Dois");
  expect(writes).toHaveLength(3);
});

test("a failed save says so and returns to the saved choice", async ({
  page,
}) => {
  await mockApi(page, { signedIn: true });
  await page.route("**/api/v1/account", (route) =>
    route.fulfill({ status: 503 }),
  );
  await page.goto("/settings");
  const before = await page.locator("#theme").inputValue();
  await page
    .locator("#theme")
    .selectOption(before === "dark" ? "light" : "dark");
  await expect(page.getByRole("alert")).toBeVisible();
  await expect(page.locator("#theme")).toHaveValue(before);
  await expect(page.getByText("Settings saved.")).toHaveCount(0);
});

test("settings and workspace agree on the personal RSS link", async ({
  page,
}) => {
  await mockApi(page, { signedIn: true, locale: "pt-BR" });
  await page.goto("/settings");
  const settings = page.locator(".settings-sections");
  await expect(settings.getByRole("link", { name: "Fontes" })).toHaveAttribute(
    "href",
    "/sources",
  );
  const links = page.getByRole("link", { name: "RSS pessoal", exact: true });
  if (process.env.VITE_PERSONAL_RSS === "true") {
    await expect(links).toHaveCount(2);
    for (const link of await links.all())
      await expect(link).toHaveAttribute("href", "/personal-rss?lang=pt-BR");
  } else {
    await expect(links).toHaveCount(0);
  }
});

test("changing one setting leaves a newer change from another tab in place", async ({
  page,
  context,
}) => {
  const other = await context.newPage();
  let profile = { ...readerFixture, locale: "en", theme: "system" };
  for (const window of [page, other]) {
    await mockApi(window, { signedIn: true });
    await window.route("**/api/v1/session", (route) =>
      route.fulfill({ json: { user: profile } }),
    );
    await window.route("**/api/v1/account", (route) => {
      expect(route.request().method()).toBe("PATCH");
      profile = { ...profile, ...route.request().postDataJSON() };
      return route.fulfill({ json: profile });
    });
    await window.goto("/settings");
    await expect(window.locator("#name")).toHaveValue(profile.display_name);
  }
  await page.locator("#name").fill("New reader name");
  await page.locator("#name").blur();
  await expect.poll(() => profile.display_name).toBe("New reader name");
  await other.locator("#theme").selectOption("dark");
  await expect.poll(() => profile.theme).toBe("dark");
  expect(profile.display_name).toBe("New reader name");
  await expect(other.locator("#name")).toHaveValue("New reader name");
});
