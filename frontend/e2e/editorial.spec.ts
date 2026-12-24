import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { storyFixture } from "../src/fixtures";
for (const width of [320, 768, 1024, 1440]) {
  test(`editorial layout, keyboard access and analysis at ${width}px`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 1000 });
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    let revision = 1;
    const posts: unknown[] = [];
    await page.route("**/api/v1/**", async (route) => {
      const request = route.request();
      if (request.url().endsWith("/session")) {
        await route.fulfill({ json: { user: { id: "reader" } } });
        return;
      }
      if (request.method() !== "GET")
        expect(request.headers()["x-tellurium-client"]).toBe("1");
      if (request.method() === "PUT") {
        expect(request.postDataJSON()).toEqual({ revision: 2 });
        revision = 2;
        await route.fulfill({ status: 204 });
        return;
      }
      if (request.method() === "POST") {
        posts.push(request.postDataJSON());
        await route.fulfill({
          json: {
            provider: "deterministic",
            model: "local",
            reporting: "Departure moved from 08:15 to 08:35.",
            question: null,
            text: "Arrival time is unknown. Check the revised departure.",
            evidence_ids: ["change"],
            used_context: true,
          },
        });
        return;
      }
      if (request.url().includes("/evidence/")) {
        await route.fulfill({ json: storyFixture.sources[0] });
        return;
      }
      const story = {
        ...storyFixture,
        read_revision: revision,
        unread_count: revision === 1 ? 1 : 0,
      };
      await route.fulfill({
        json: request.url().endsWith("/stories") ? { stories: [story] } : story,
      });
    });
    await page.goto("/");
    await expect(
      page.getByRole("heading", { name: storyFixture.title, level: 1 }),
    ).toBeVisible();
    await page.evaluate(() => document.fonts.ready);
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    ).toBe(true);
    await page.screenshot({
      path: `test-results/home-${width}.png`,
      fullPage: true,
    });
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
      path: `test-results/home-${width}.png`,
      fullPage: true,
    });
    await page.getByRole("link", { name: /Follow the story/ }).click();
    await expect(page.getByText(/Reading saved/)).toBeVisible();
    await expect(
      page.getByRole("heading", { name: /what changed/i }),
    ).toBeVisible();
    const changes = page.locator(".changes");
    const illustration = page.locator(".route-art");
    expect((await changes.boundingBox())!.y).toBeLessThan(
      (await illustration.boundingBox())!.y,
    );
    await page.getByRole("button", { name: /View source/ }).click();
    await expect(page.getByText("Revised timetable bulletin")).toBeVisible();
    expect(posts).toHaveLength(0);
    await page.getByRole("button", { name: "Commuter" }).click();
    await expect(
      page.getByRole("button", { name: /Request analysis/ }),
    ).toBeDisabled();
    await page.getByRole("checkbox").check();
    await page.getByRole("button", { name: /Request analysis/ }).click();
    await expect(
      page.getByText("Arrival time is unknown. Check the revised departure."),
    ).toBeVisible();
    await expect(page.getByText(/Departure moved from/)).toBeVisible();
    await expect(page.getByText("Question to check")).toHaveCount(0);
    expect(posts).toEqual([
      {
        context: "I commute on Route 24 and need to arrive by 09:00.",
        consent: true,
        revision: 2,
        provider: "deterministic",
        model: "local-v1",
      },
    ]);
    expect(
      await page.evaluate(() => [localStorage.length, sessionStorage.length]),
    ).toEqual([0, 0]);
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    ).toBe(true);
    await page.screenshot({
      path: `test-results/story-${width}.png`,
      fullPage: true,
    });
    await page
      .getByRole("link", { name: /The front page/ })
      .first()
      .click();
    await page.getByRole("link", { name: /Follow the story/ }).click();
    await expect(
      page.getByText("No new material developments since your last reading."),
    ).toBeVisible();
    await expect(page.getByRole("textbox")).toHaveValue("");
    expect(errors).toEqual([]);
  });
}
