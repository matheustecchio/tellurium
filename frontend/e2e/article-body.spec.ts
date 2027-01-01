import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { mockApi } from "./mock-api";
import { storyFixture } from "../src/fixtures";

test("a story with a body shows its sections, sources and figures", async ({
  page,
}) => {
  await mockApi(page, { locale: "en" });
  const story = storyFixture;
  const source = story.sources[0];
  await page.route(`**/api/v1/stories/${story.id}?*`, (route) =>
    route.fulfill({
      json: {
        ...story,
        article: {
          points: ["The first departure is later."],
          sections: [
            {
              heading: "A later start",
              paragraphs: ["First paragraph.", "Second paragraph."],
              sources: [source.id],
            },
          ],
          table: {
            columns: ["Before", "Now", "Next month"],
            rows: [["First departure on weekdays", "08:15", "08:35", "08:35"]],
            source: source.id,
          },
          unknowns: ["The reason was not given."],
        },
      },
    }),
  );
  await page.goto(`/stories/${story.id}`);
  const body = page.locator(".article-body");
  await expect(body.getByRole("heading")).toHaveText([
    "In brief",
    "A later start",
    "The numbers",
  ]);
  const context = page.locator(".background");
  await expect(context.getByRole("heading")).toHaveText([
    "Context",
    "What is still unknown",
  ]);
  await expect(context.getByRole("listitem")).toHaveText([
    "The reason was not given.",
  ]);
  await expect(
    body.getByRole("row", { name: /First departure on weekdays/ }),
  ).toContainText("08:35");
  await expect(
    body.getByRole("button", { name: source.publisher }).first(),
  ).toBeVisible();

  for (const colorScheme of ["light", "dark"] as const) {
    // Colour transitions would be measured halfway through the change.
    await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  }
  await page.setViewportSize({ width: 320, height: 800 });
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBe(true);
});

test("a story without a body keeps its current layout", async ({ page }) => {
  await mockApi(page, { locale: "en" });
  await page.goto(`/stories/${storyFixture.id}`);
  await expect(page.locator(".timeline")).toBeVisible();
  await expect(page.locator(".article-body")).toHaveCount(0);
});

test("a reader who is up to date goes straight to the story", async ({
  page,
}) => {
  const state = await mockApi(page, { signedIn: true, locale: "pt-BR" });
  await page.goto("/stories/route-24");
  await expect(page.locator(".changes")).toBeVisible();
  await expect(page.locator(".read-status")).toContainText("Leitura salva");

  await page.reload();
  await expect(
    page.getByRole("heading", { name: "Linha do tempo", exact: true }),
  ).toBeVisible();
  await expect(page.locator(".changes")).toHaveCount(0);
  await expect(page.getByText("Você está em dia")).toHaveCount(0);
  // The visit is still recorded, and a failure to record it is still shown.
  await expect
    .poll(() => state.writes.filter((write) => write.path.endsWith("/read")))
    .toHaveLength(2);
  await page.route("**/api/v1/stories/route-24/read", (route) =>
    route.fulfill({ status: 503, json: { code: "unavailable" } }),
  );
  await page.reload();
  const retry = page.locator(".read-status button");
  await expect(retry).toBeVisible();
  await page.unroute("**/api/v1/stories/route-24/read");
  await retry.click();
  await expect(page.locator(".read-status")).toHaveClass(/sr-only/);
  await expect(page.locator(".read-status")).toContainText("Leitura salva");
});

test("a story shows its number and ends without an analysis form", async ({
  page,
}) => {
  await mockApi(page);
  await page.route(`**/api/v1/stories/${storyFixture.id}?*`, (route) =>
    route.fulfill({
      json: {
        ...storyFixture,
        number: 24,
        read_revision: null,
        unread_count: 0,
      },
    }),
  );
  await page.goto(`/stories/${storyFixture.id}`);
  await expect(page.locator(".story-header .story-number")).toHaveText("#24");
  // A first visit starts with the story as well, without a notice panel.
  await expect(page.locator(".story-body > section > h2")).toHaveText([
    "Context",
  ]);
  await expect(page.locator(".changes")).toHaveCount(0);
  await expect(page.locator(".story-body textarea")).toHaveCount(0);

  await page.goto("/");
  await expect(page.locator(".story-number").first()).toHaveText("#1");
});
