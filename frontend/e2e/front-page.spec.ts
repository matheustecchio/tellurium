import { test, expect, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { mockApi } from "./mock-api";
import { storyFixture } from "../src/fixtures";

// Unused height at the end of a panel, below its last visible content.
const emptySpace = (page: Page, selector: string) =>
  page.locator(selector).evaluate((panel) => {
    const style = getComputedStyle(panel);
    const end = Math.max(
      ...[...panel.children].map((item) => item.getBoundingClientRect().bottom),
    );
    return (
      panel.getBoundingClientRect().bottom -
      parseFloat(style.paddingBottom) -
      parseFloat(style.borderBottomWidth) -
      end
    );
  });
const bottom = async (page: Page, selector: string) => {
  const box = (await page.locator(selector).boundingBox())!;
  return box.y + box.height;
};

test("the front page shows what changed below the lead without marking it read", async ({
  page,
}) => {
  const state = await mockApi(page, { signedIn: true, locale: "pt-BR" });
  await page.setViewportSize({ width: 1200, height: 930 });
  await page.goto("/");
  const changes = page.getByRole("region", { name: "O que mudou" });
  await expect(changes.getByText("Desde sua última leitura")).toBeVisible();
  await expect(changes.locator(".old-value")).toHaveText("08:15");
  await expect(changes.locator(".value-change strong")).toHaveText("08:35");
  await expect(changes.getByRole("link")).toHaveAttribute(
    "href",
    "/stories/route-24",
  );
  // Both columns end together, so no empty area is left below the lead.
  expect(
    Math.abs(
      (await bottom(page, ".front-lead")) - (await bottom(page, ".latest")),
    ),
  ).toBeLessThanOrEqual(1);
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  expect(state.writes).toEqual([]);

  await page.setViewportSize({ width: 320, height: 800 });
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBe(true);
});

test("a reader with no changes sees another story below the lead", async ({
  page,
}) => {
  await mockApi(page, { locale: "pt-BR" });
  await page.setViewportSize({ width: 1200, height: 930 });
  await page.goto("/");
  await expect(page.locator(".front-lead .story-card")).toHaveCount(1);
  await expect(page.locator(".front-changes")).toHaveCount(0);
  const ids = await page
    .locator("[data-story-id]")
    .evaluateAll((items) =>
      items.map((item) => item.getAttribute("data-story-id")),
    );
  expect(new Set(ids).size).toBe(ids.length);
  expect(await emptySpace(page, ".latest")).toBeLessThan(60);
  expect(await emptySpace(page, ".front-lead > .story-card")).toBeLessThan(60);
  expect(
    Math.abs(
      (await bottom(page, ".front-lead")) - (await bottom(page, ".latest")),
    ),
  ).toBeLessThanOrEqual(1);
});

test("several changes appear once each and leave the rest in the lists", async ({
  page,
}) => {
  await mockApi(page, { signedIn: true });
  const stories = Array.from({ length: 9 }, (_, index) => ({
    ...storyFixture,
    id: "story-" + index,
    title: "Timetable " + index,
    ...(index > 4 ? { read_revision: null, unread_count: 0 } : {}),
  }));
  await page.route("**/api/v1/stories?*", (route) =>
    route.fulfill({ json: { stories } }),
  );
  await page.route("**/api/v1/stories/story-*", (route) => {
    const id = new URL(route.request().url()).pathname.split("/").pop();
    return route.fulfill({ json: stories.find((story) => story.id === id) });
  });
  await page.goto("/");
  const changes = page.getByRole("region", { name: "What changed" });
  await expect(changes.locator(".value-change")).toHaveCount(3);
  // The lead title is not repeated; other changes are named by their story.
  await expect(changes.getByRole("link")).toHaveText([
    "Departure revised",
    "Timetable 1",
    "Timetable 2",
  ]);
  await expect(page.locator(".latest .story-card")).toHaveCount(4);
  const ids = await page
    .locator("[data-story-id]")
    .evaluateAll((items) =>
      items.map((item) => item.getAttribute("data-story-id")),
    );
  expect(ids.sort()).toEqual(stories.map((story) => story.id));
});

test("the changes stay reachable when their details cannot be loaded", async ({
  page,
}) => {
  await mockApi(page, { signedIn: true });
  await page.route("**/api/v1/stories/route-24?**", (route) =>
    route.fulfill({ status: 503, json: { code: "unavailable" } }),
  );
  await page.goto("/");
  const changes = page.getByRole("region", { name: "What changed" });
  await expect(changes.getByRole("link")).toHaveText(
    "Route 24 departure moves to 08:35",
  );
  await expect(changes.locator(".value-change")).toHaveCount(0);
});
