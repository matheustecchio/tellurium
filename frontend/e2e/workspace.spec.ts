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

test("the selected Gentum palettes survive mode changes and reload", async ({
  page,
}) => {
  await mockApi(page);
  await page.goto("/settings");
  const theme = page.getByRole("combobox", { name: "Theme", exact: true });
  const save = page.getByRole("button", { name: "Save settings" });
  await theme.selectOption("dark");
  await page.getByRole("button", { name: "Midnight", exact: true }).click();
  await save.click();
  await expect(page.locator("html")).toHaveAttribute(
    "data-palette",
    "Midnight",
  );
  await theme.selectOption("light");
  await page.getByRole("button", { name: "Linen", exact: true }).click();
  await save.click();
  await expect(page.locator("html")).toHaveAttribute("data-palette", "Linen");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-palette", "Linen");
  await theme.selectOption("dark");
  await save.click();
  await expect(page.locator("html")).toHaveAttribute(
    "data-palette",
    "Midnight",
  );
});

test("device appearance previews immediately and follows system mode after saving", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 900 });
  await page.emulateMedia({ colorScheme: "light" });
  await mockApi(page, { signedIn: true });
  const accountWrites: unknown[] = [];
  page.on("request", (request) => {
    if (request.method() === "PUT" && request.url().endsWith("/account"))
      accountWrites.push(request.postDataJSON());
  });
  await page.goto("/settings");
  await page.getByLabel("Theme", { exact: true }).selectOption("system");
  await page.getByLabel("Accent color").selectOption("indigo");
  await page.getByLabel("Reading font").selectOption("serif");
  await page.getByLabel("Panel corners").selectOption("square");
  const preview = page.getByRole("region", { name: "Appearance preview" });
  await expect(preview).toHaveAttribute("data-scheme", "light");
  await expect(preview).toHaveCSS("border-radius", "0px");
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
  expect(
    (await new AxeBuilder({ page }).include(".settings-paper").analyze())
      .violations,
  ).toEqual([]);
  await page.getByRole("button", { name: "Save settings" }).click();
  await expect(page.getByText("Settings saved.")).toBeVisible();
  expect(accountWrites).toEqual([
    { display_name: "Test Reader", locale: "en", theme: "system" },
  ]);
  await page.reload();
  await expect(page.getByLabel("Accent color")).toHaveValue("indigo");
  await expect(page.getByLabel("Reading font")).toHaveValue("serif");
  await expect(page.getByLabel("Panel corners")).toHaveValue("square");
  await page.goto("/stories/route-24");
  await expect(
    page.locator(".story-body p:not(.eyebrow, .meta, .read-status)").first(),
  ).toHaveCSS("font-family", /Georgia/);
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(320);

  await page.goto("/settings");
  await page.getByRole("button", { name: "Reset appearance" }).click();
  await expect(page.getByLabel("Theme", { exact: true })).toHaveValue("system");
  await expect(page.getByLabel("Accent color")).toHaveValue("palette");
  await expect(page.getByLabel("Reading font")).toHaveValue("system");
  await expect(page.getByLabel("Panel corners")).toHaveValue("classic");
  await page.getByRole("button", { name: "Save settings" }).click();
  await expect(page.getByText("Settings saved.")).toBeVisible();
  expect(
    await page.evaluate(() =>
      localStorage.getItem("tellurium.appearance.reader"),
    ),
  ).toBeNull();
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
