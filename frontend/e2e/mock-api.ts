import { expect, type Page } from "@playwright/test";
import {
  civicFixtures,
  readerFixture,
  providerFixture,
  sourceFixture,
  topicFixtures,
} from "../src/fixtures";
import type { User, Provider, Language } from "../src/api";
export async function mockApi(
  page: Page,
  options: { signedIn?: boolean; admin?: boolean; locale?: Language } = {},
) {
  let user: User | null = options.signedIn
    ? {
        ...readerFixture,
        is_admin: options.admin ?? false,
        locale: options.locale ?? "en",
      }
    : null;
  let provider: Provider = { ...providerFixture };
  const bookmarks = new Set<string>();
  const follows = new Set<string>();
  const reads = new Map<string, number>();
  const analysis: unknown[] = [];
  const writes: { path: string; body: unknown }[] = [];
  const sources = [
    { ...sourceFixture },
    {
      ...sourceFixture,
      id: "official",
      name: "Official observations",
      kind: "official",
      allow_ai: false,
      enabled: false,
    },
    {
      ...sourceFixture,
      id: "review-pending",
      name: "Discovery review",
      kind: "discovery",
      review_status: "pending",
      allow_ai: false,
      allow_storage: false,
      allow_display: false,
      enabled: false,
      license_url: null,
    },
  ] as const;
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.route("**/api/v1/**", async (route) => {
    const request = route.request();
    const url = new URL(request.url());
    const path = url.pathname.slice("/api/v1".length);
    const locale = url.searchParams.get("lang") === "pt-BR" ? "pt-BR" : "en";
    const method = request.method();
    const body =
      method === "GET"
        ? undefined
        : request.postData()
          ? request.postDataJSON()
          : undefined;
    if (method !== "GET") {
      expect(request.headers()["x-tellurium-client"]).toBe("1");
      writes.push({ path, body });
    }
    const respond = (value: unknown, status = 200) =>
      route.fulfill({
        status,
        json: value,
        headers: { "Cache-Control": "no-store" },
      });
    const empty = () =>
      route.fulfill({ status: 204, headers: { "Cache-Control": "no-store" } });
    if (path === "/auth/options")
      return respond({ registration: "local", recovery: false });
    if (path === "/session") return respond({ user });
    if (path === "/auth/register" || path === "/auth/login") {
      user = {
        ...readerFixture,
        ...(path.endsWith("register")
          ? {
              display_name: body.display_name,
              locale: body.locale,
              theme: body.theme,
            }
          : {}),
        is_admin: options.admin ?? false,
      };
      return respond(user, path.endsWith("register") ? 201 : 200);
    }
    if (path === "/auth/logout") {
      user = null;
      return empty();
    }
    if (path === "/account") {
      if (!user)
        return respond({ code: "unauthorized", message: "Sign in" }, 401);
      user = { ...user, ...body };
      return respond(user);
    }
    if (path === "/provider") {
      if (!user)
        return respond({ code: "unauthorized", message: "Sign in" }, 401);
      if (method === "PUT") {
        provider = {
          ...provider,
          provider: body.provider,
          model: body.model,
          ...(body.context !== undefined ? { context: body.context } : {}),
          has_key: body.api_key ? true : provider.has_key,
        };
        return respond(provider);
      }
      if (method === "DELETE") {
        provider = { ...providerFixture };
        return empty();
      }
      return respond(provider);
    }
    if (path === "/topics")
      return respond({
        topics: topicFixtures(locale).map((topic) => ({
          ...topic,
          followed: !!user && follows.has(topic.id),
        })),
      });
    if (path.startsWith("/topics/") && path.endsWith("/follow")) {
      const id = decodeURIComponent(path.split("/")[2]);
      if (body.enabled) follows.add(id);
      else follows.delete(id);
      return empty();
    }
    if (path === "/sources") return respond({ sources });
    if (path.startsWith("/sources/") && method === "PUT") {
      if (!user?.is_admin)
        return respond({ code: "forbidden", message: "Admin required" }, 403);
      return empty();
    }
    const stories = civicFixtures(locale).map((story) => ({
      ...story,
      read_revision: user ? (reads.get(story.id) ?? story.read_revision) : null,
      unread_count: user ? (reads.has(story.id) ? 0 : story.unread_count) : 0,
      bookmarked: !!user && bookmarks.has(story.id),
      read_at: reads.has(story.id) ? "2026-12-23T12:00:00Z" : null,
    }));
    if (path === "/stories") {
      let result = stories;
      const q = url.searchParams.get("q")?.toLowerCase();
      const topic = url.searchParams.get("topic");
      const view = url.searchParams.get("view");
      if (q)
        result = result.filter((s) =>
          `${s.title} ${s.summary}`.toLowerCase().includes(q),
        );
      if (topic) result = result.filter((s) => s.topic === topic);
      if (view === "bookmarks")
        result = result.filter((s) => bookmarks.has(s.id));
      if (view === "updates")
        result = result.filter(
          (s) => s.read_revision !== null && s.read_revision < s.revision,
        );
      if (view === "history") result = result.filter((s) => reads.has(s.id));
      if (view === "following")
        result = result.filter((s) => follows.has(s.topic));
      if (view === "home" && user)
        result = [...result].sort(
          (a, b) => Number(follows.has(b.topic)) - Number(follows.has(a.topic)),
        );
      const offset = Number(url.searchParams.get("offset")) || 0;
      return respond({
        stories: result.slice(
          offset,
          offset + Number(url.searchParams.get("limit") ?? 30),
        ),
      });
    }
    if (path.startsWith("/evidence/")) {
      const id = decodeURIComponent(path.split("/")[2]);
      return respond(
        stories.flatMap((s) => s.sources).find((s) => s.id === id),
      );
    }
    if (path.startsWith("/stories/")) {
      const id = decodeURIComponent(path.split("/")[2]);
      const story = stories.find((s) => s.id === id);
      if (!story)
        return respond({ code: "not_found", message: "Not found" }, 404);
      if (path.endsWith("/read")) {
        if (!user)
          return respond({ code: "unauthorized", message: "Sign in" }, 401);
        expect(body.revision).toBe(story.revision);
        reads.set(id, Math.max(reads.get(id) ?? 0, body.revision));
        return empty();
      }
      if (path.endsWith("/bookmark")) {
        if (body.enabled) bookmarks.add(id);
        else bookmarks.delete(id);
        return empty();
      }
      if (path.endsWith("/analysis")) {
        analysis.push(body);
        expect(body.revision).toBe(story.revision);
        expect(body.provider).toBe(user ? provider.provider : "deterministic");
        expect(body.model).toBe(user ? provider.model : "local-v1");
        expect(body.consent).toBe(true);
        return respond({
          provider: body.provider,
          model: body.model,
          text:
            locale === "en"
              ? "Interpretation only. Arrival time remains unknown."
              : "Somente interpretação. O horário de chegada continua desconhecido.",
          reporting: "Reported · Departure change · 08:15 → 08:35",
          question: null,
          evidence_ids: [story.sources[0].id],
          used_context: !!body.context,
        });
      }
      return respond(story);
    }
    throw new Error(`Unexpected mock API route: ${method} ${path}`);
  });
  return {
    analysis,
    writes,
    errors,
    bookmarks,
    follows,
    reads,
    setProvider: (value: Provider) => {
      provider = value;
    },
  };
}
