import { expect, test } from "@playwright/test";
import corpus from "../../backend/fixtures/analysis-evaluation-v1.json" with { type: "json" };
import { providerFixture, storyFixture } from "../src/fixtures";
import { mockApi } from "./mock-api";

const endpoint = "https://analysis.example.invalid/v1";
const model = "evaluation-v1";
const transport = corpus.topics.find((topic) => topic.topic === "transport")!;

for (const locale of ["en", "pt-BR"] as const) {
  test(`replays evaluated interpretation and chooses local analysis in ${locale}`, async ({
    page,
  }) => {
    const pt = locale === "pt-BR";
    const state = await mockApi(page, { signedIn: true, locale });
    const example = transport[locale];
    state.setProvider({
      ...providerFixture,
      provider: "openai-compatible",
      model,
      endpoint,
      has_key: true,
      external_enabled: true,
    });
    let requests = 0;
    const external: string[] = [];
    const diagnostics: string[] = [];
    page.on("request", (request) => {
      if (!request.url().startsWith("http://127.0.0.1:4276/"))
        external.push(request.url());
    });
    page.on("console", (event) => diagnostics.push(event.text()));
    const evidence = storyFixture.sources[0];
    await page.route("**/api/v1/stories/route-24/analysis?*", async (route) => {
      const request = route.request().postDataJSON();
      requests += 1;
      const local = requests === 3;
      expect(request).toEqual({
        context: local ? "" : example.context,
        consent: true,
        revision: storyFixture.revision,
        provider: local ? "deterministic" : "openai-compatible",
        model: local ? "local-v1" : model,
        ...(local ? {} : { endpoint }),
      });
      await route.fulfill({
        json: {
          provider: request.provider,
          model: request.model,
          reporting: pt
            ? "Relatado · 08:15 → 08:35"
            : "Reported · 08:15 → 08:35",
          text: local
            ? pt
              ? "O horário de chegada continua desconhecido."
              : "Arrival time remains unknown."
            : example.relevance,
          question: null,
          evidence_ids: [requests === 2 ? "fixture-unavailable" : evidence.id],
          used_context: !local,
        },
        headers: { "Cache-Control": "no-store" },
      });
    });
    await page.goto("/stories/route-24");
    const result = page.locator(".analysis-result");
    const button = page.locator('[data-action="request-analysis"]');
    const consent = page.locator(".analysis input[type=checkbox]");
    const context = page.locator("#analysis-context");
    const snapshot = () =>
      page.evaluate(async () => {
        const response = await fetch(
          "/api/v1/stories/route-24?lang=" + document.documentElement.lang,
        );
        const data = await response.json();
        return JSON.stringify([
          data.revision,
          data.summary,
          data.timeline,
          data.sources,
          data.read_revision,
          data.bookmarked,
        ]);
      });
    await expect(page.getByText(endpoint, { exact: true })).toBeVisible();
    await expect(consent).toHaveAccessibleDescription(endpoint);
    await expect(page.locator(".read-status")).toBeVisible();
    await expect
      .poll(() => state.reads.get("route-24"))
      .toBe(storyFixture.revision);
    const before = await snapshot();
    const submit = async () => {
      await context.fill(example.context);
      await expect(button).toBeDisabled();
      await consent.check();
      await consent.focus();
      await page.keyboard.press("Tab");
      await expect(button).toBeFocused();
      await page.keyboard.press("Enter");
    };
    await submit();
    await expect(result).toContainText(example.relevance);
    await expect(button).toBeFocused();
    await expect(button).toBeDisabled();
    await expect(page.locator(".analysis > [role=status]")).toHaveText(
      pt
        ? "Interpretação pronta. Um novo envio exige nova autorização."
        : "Interpretation ready. Sending again requires new consent.",
    );
    await page.keyboard.press("Enter");
    expect(requests).toBe(1);
    await expect(result).toContainText(
      pt ? "Interpretação gerada" : "Generated interpretation",
    );
    await expect(result.locator(".cited-observation")).toContainText(
      "08:15 → 08:35",
    );
    await result
      .getByRole("button", {
        name: pt ? "Evidências da análise" : "Analysis evidence",
      })
      .click();
    await expect(
      result.getByText(evidence.publisher, { exact: true }),
    ).toBeVisible();
    await expect(context).toHaveValue("");
    await submit();
    await expect(page.locator(".analysis [role=alert]")).toBeVisible();
    await expect(result).toHaveCount(0);
    expect(await snapshot()).toBe(before);

    await page
      .getByRole("button", {
        name: pt
          ? "Usar análise neste servidor"
          : "Use analysis on this server",
      })
      .click();
    await expect(context).toHaveValue("");
    await expect(button).toBeDisabled();
    expect(requests).toBe(2);
    await consent.check();
    await button.click();
    await expect(result).toContainText("deterministic / local-v1");
    expect(requests).toBe(3);
    expect(await snapshot()).toBe(before);
    expect(state.writes.some((write) => write.path === "/provider")).toBe(
      false,
    );
    expect(external).toEqual([]);
    expect(state.errors).toEqual([]);
    expect(diagnostics.some((line) => line.includes(example.context))).toBe(
      false,
    );
    expect(
      await page.evaluate(async () => {
        for (const name of await caches.keys()) {
          for (const request of await (await caches.open(name)).keys()) {
            if (new URL(request.url).pathname.startsWith("/api/")) return false;
          }
        }
        return localStorage.length === 0 && sessionStorage.length === 0;
      }),
    ).toBe(true);
  });
}
