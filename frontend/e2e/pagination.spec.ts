import { test, expect } from "@playwright/test";
import { storyFixture } from "../src/fixtures";
import { mockApi } from "./mock-api";

test("a full last page has no dead next link and keeps the search filters", async ({
  page,
}) => {
  await mockApi(page);
  const items = Array.from({ length: 24 }, (_, i) => ({
    ...storyFixture,
    id: "route-" + (i + 1),
    title: "Timetable " + (i + 1),
  }));
  const offsets: number[] = [];
  await page.route("**/api/v1/stories?*", async (route) => {
    const params = new URL(route.request().url()).searchParams;
    const start = Number(params.get("offset"));
    const limit = Number(params.get("limit"));
    offsets.push(start);
    await route.fulfill({
      json: { stories: items.slice(start, start + limit) },
    });
  });
  const cards = page.locator("[data-story-id]");
  await page.goto("/search?q=Timetable&topic=transport");
  await expect(cards).toHaveCount(12);
  await expect(cards.last()).toHaveAttribute("data-story-id", "route-12");
  const next = page.getByRole("link", { name: "Next page" });
  await next.click();
  await expect(cards).toHaveCount(12);
  await expect(cards.first()).toHaveAttribute("data-story-id", "route-13");
  await expect(cards.last()).toHaveAttribute("data-story-id", "route-24");
  await expect(next).toHaveCount(0);
  await expect(page.getByRole("searchbox")).toHaveValue("Timetable");
  await expect(page.locator("#search-topic")).toHaveValue("transport");
  items.splice(12);
  await page.reload();
  const previous = page.getByRole("link", { name: "Previous page" });
  await expect(previous).toBeVisible();
  await previous.click();
  await expect(cards).toHaveCount(12);
  await expect(next).toHaveCount(0);
  await page.goto("/latest?offset=2.5");
  await expect(cards.first()).toHaveAttribute("data-story-id", "route-1");
  expect(offsets).toEqual([0, 12, 12, 0, 0]);
});
