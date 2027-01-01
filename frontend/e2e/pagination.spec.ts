import { test, expect, type Page } from "@playwright/test";
import { storyFixture } from "../src/fixtures";
import { mockApi } from "./mock-api";

async function feed(page: Page, count: number) {
  await mockApi(page);
  const items = Array.from({ length: count }, (_, i) => ({
    ...storyFixture,
    id: "route-" + (i + 1),
    number: i + 1,
    title: "Timetable " + (i + 1),
  }));
  const requests: string[] = [];
  const failures = { next: false };
  await page.route("**/api/v1/stories?*", async (route) => {
    const params = new URL(route.request().url()).searchParams;
    const start = Number(params.get("offset"));
    const limit = Number(params.get("limit"));
    requests.push(`${start}+${limit}`);
    if (start > 0 && failures.next) return route.fulfill({ status: 503 });
    await route.fulfill({
      json: { stories: items.slice(start, start + limit) },
    });
  });
  return { items, requests, failures, cards: page.locator("[data-story-id]") };
}
const toEnd = (page: Page) =>
  page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));

test("scrolling adds stories until the list ends and keeps the search filters", async ({
  page,
}) => {
  const { requests, cards } = await feed(page, 36);
  await page.goto("/search?q=Timetable&topic=transport");
  await expect(cards).toHaveCount(12);
  expect(requests).toEqual(["0+13"]);
  await toEnd(page);
  await expect(cards).toHaveCount(24);
  await expect(page.getByText("24 stories in the list")).toBeAttached();
  await toEnd(page);
  await expect(cards).toHaveCount(36);
  await expect(cards.last()).toHaveAttribute("data-story-id", "route-36");
  await expect(page.getByRole("button", { name: "Load more" })).toHaveCount(0);
  await toEnd(page);
  expect(requests).toEqual(["0+13", "12+13", "24+13"]);
  await expect(page.getByRole("searchbox")).toHaveValue("Timetable");
  await expect(page.locator("#search-topic")).toHaveValue("transport");
});

test("Back returns to the same story in a long list", async ({ page }) => {
  const { items, requests, cards } = await feed(page, 60);
  await page.goto("/latest");
  await expect(cards).toHaveCount(12);
  await toEnd(page);
  await expect(cards).toHaveCount(24);
  const card = page.locator('[data-story-id="route-20"]');
  await card.scrollIntoViewIfNeeded();
  const top = () => card.evaluate((item) => item.getBoundingClientRect().top);
  const before = await top();
  const shown = await cards.count();
  await card.getByRole("link").first().click();
  await expect(page).toHaveURL(/stories\/route-20$/);
  // A new report at the top must not push the reader off their story.
  items.unshift(
    ...["a", "b", "c"].map((id) => ({ ...items[0], id: "new-" + id })),
  );
  requests.length = 0;
  await page.goBack();
  await expect(cards.first()).toHaveAttribute("data-story-id", "new-a");
  expect(requests[0]).toBe(`0+${shown + 1}`);
  await expect
    .poll(async () => Math.abs((await top()) - before))
    .toBeLessThan(4);
});

test("a failed load keeps the stories and waits for the reader to retry", async ({
  page,
}) => {
  const { requests, failures, cards } = await feed(page, 20);
  failures.next = true;
  await page.goto("/latest");
  await expect(cards).toHaveCount(12);
  await toEnd(page);
  await expect(page.getByRole("alert")).toHaveText(
    "Could not load more stories.",
  );
  await expect(cards).toHaveCount(12);
  expect(requests).toEqual(["0+13", "12+13"]);
  failures.next = false;
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(cards).toHaveCount(20);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a story that moves between requests appears once", async ({ page }) => {
  const { items, cards } = await feed(page, 20);
  await page.goto("/latest");
  await expect(cards).toHaveCount(12);
  items.unshift({ ...items[0], id: "breaking" });
  await toEnd(page);
  await expect(cards).toHaveCount(20);
  await expect(page.locator('[data-story-id="route-12"]')).toHaveCount(1);
});

test("a reader can load more with a button instead of scrolling", async ({
  page,
}) => {
  const { requests, cards } = await feed(page, 20);
  await page.goto("/settings");
  await page.getByRole("switch", { name: "Load more while scrolling" }).click();
  await page.goto("/latest");
  await expect(cards).toHaveCount(12);
  await toEnd(page);
  await page.waitForTimeout(300);
  expect(requests).toEqual(["0+13"]);
  await page.getByRole("button", { name: "Load more" }).click();
  await expect(cards).toHaveCount(20);
});
