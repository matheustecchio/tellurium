import { beforeEach, afterEach, describe, it, expect, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import { version } from "../package.json";
import userEvent from "@testing-library/user-event";
import App from "./App";
import { runStartupUpdateCheck } from "./native";
import {
  storyFixture,
  readerFixture,
  sourceFixture,
  topicFixtures,
  civicFixtures,
} from "./fixtures";
import { externalHref } from "./external";
import { translator, messages } from "./i18n";
import { api } from "./api";
const fetchMock = vi.fn<typeof fetch>();
const json = (value: unknown, status = 200) =>
  new Response(JSON.stringify(value), { status });
let guest = false;
beforeEach(() => {
  history.replaceState({}, "", "/stories/route-24");
  localStorage.clear();
  guest = false;
  vi.stubGlobal("fetch", fetchMock);
  fetchMock.mockReset();
  fetchMock.mockImplementation(async (input, init) => {
    const url = new URL(String(input), "http://localhost");
    if (url.pathname.endsWith("/session"))
      return json({ user: guest ? null : readerFixture });
    if (url.pathname.endsWith("/sources"))
      return json({ sources: [sourceFixture] });
    if (url.pathname.endsWith("/topics"))
      return json({ topics: topicFixtures() });
    if (init?.method === "PUT") return new Response(null, { status: 204 });
    if (url.pathname.endsWith("/auth/logout"))
      return new Response(null, { status: 204 });
    if (url.pathname.includes("/evidence/"))
      return json(
        storyFixture.sources.find((source) => url.pathname.endsWith(source.id)),
      );
    return json(
      url.pathname.endsWith("/stories")
        ? { stories: civicFixtures() }
        : storyFixture,
    );
  });
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});
it("shows Portuguese release notes and disabled updates in desktop settings", async () => {
  history.replaceState({}, "", "/settings");
  const invoke = vi.fn().mockImplementation((command) =>
    Promise.resolve(
      command === "desktop_update"
        ? { status: "disabled", channel: null }
        : {
            status: 200,
            body: JSON.stringify({
              user: { ...readerFixture, locale: "pt-BR" },
            }),
          },
    ),
  );
  vi.stubGlobal("__TAURI__", { core: { invoke } });

  render(<App />);

  const updates = within(
    await screen.findByRole("region", { name: "Atualizações do aplicativo" }),
  );
  expect(updates.getByText(`Tellurium versão ${version}`)).toBeVisible();
  expect(
    updates.getByRole("heading", { name: "Notas da versão" }),
  ).toBeVisible();
  expect(updates.getByText(/Acompanhe histórias em andamento/)).toBeVisible();
  expect(
    updates.getByText(
      /atualizações estão desativadas nesta versão para desktop/,
    ),
  ).toBeVisible();
  expect(updates.queryByRole("button")).not.toBeInTheDocument();
  expect(invoke).toHaveBeenCalledWith("api_request", {
    method: "GET",
    path: "/api/v1/session",
    body: null,
  });
  expect(fetchMock).not.toHaveBeenCalled();
});

it("retries a desktop update check and requires an explicit install action", async () => {
  history.replaceState({}, "", "/settings");
  let checks = 0;
  let installs = 0;
  let cancelDownload: (() => void) | undefined;
  const available = {
    status: "available",
    version: "0.2.0",
    notes: "Review the new edition.",
    channel: "updates.example.test",
  };
  const invoke = vi.fn().mockImplementation((command, data) => {
    if (command === "api_request")
      return Promise.resolve({
        status: 200,
        body: JSON.stringify({ user: readerFixture }),
      });
    const channel = available.channel;
    switch (data.action.kind) {
      case "check":
        return Promise.resolve(
          checks++ === 0 ? { status: "offline", channel } : available,
        );
      case "install":
        if (installs++ === 0)
          return Promise.resolve({ status: "unverified", channel });
        return new Promise((resolve) => {
          cancelDownload = () => resolve({ status: "cancelled", channel });
        });
      case "cancel":
        if (cancelDownload) {
          cancelDownload();
          return Promise.resolve({ status: "cancelling", channel });
        }
        return Promise.resolve({ status: "cancelled", channel });
      default:
        return Promise.resolve({ status: "idle", channel });
    }
  });
  vi.stubGlobal("__TAURI__", { core: { invoke } });
  const user = userEvent.setup();
  render(<App />);
  const updates = within(
    await screen.findByRole("region", { name: "App updates" }),
  );
  const automatic = await updates.findByRole("checkbox", {
    name: "Check for updates at startup",
  });
  expect(automatic).not.toBeChecked();
  expect(checks).toBe(0);
  await user.click(updates.getByRole("button", { name: "Check for updates" }));
  expect(
    await updates.findByText(/update channel could not be reached/i),
  ).toBeVisible();
  await user.click(updates.getByRole("button", { name: "Check for updates" }));
  expect(await updates.findByText("Review the new edition.")).toBeVisible();
  expect(invoke).not.toHaveBeenCalledWith("desktop_update", {
    action: { kind: "install", version: "0.2.0" },
  });
  await user.click(updates.getByRole("button", { name: "Cancel update" }));
  expect(await updates.findByText("Update cancelled.")).toBeVisible();
  await user.click(updates.getByRole("button", { name: "Check for updates" }));
  await user.click(
    await updates.findByRole("button", { name: "Download and install" }),
  );
  expect(
    await updates.findByText(/package could not be verified/i),
  ).toBeVisible();
  expect(invoke).toHaveBeenCalledWith("desktop_update", {
    action: { kind: "install", version: "0.2.0" },
  });
  await user.click(updates.getByRole("button", { name: "Check for updates" }));
  await user.click(
    await updates.findByRole("button", { name: "Download and install" }),
  );
  expect(
    updates.getByRole("button", { name: "Check for updates" }),
  ).toBeDisabled();
  await user.click(updates.getByRole("button", { name: "Cancel update" }));
  expect(await updates.findByText("Update cancelled.")).toBeVisible();
  await user.click(automatic);
  expect(localStorage.getItem("tellurium.updates.automatic")).toBe("true");
  const checksBeforeStartup = checks;
  await act(async () => {
    await runStartupUpdateCheck();
    await runStartupUpdateCheck();
  });
  expect(checks).toBe(checksBeforeStartup + 1);
  expect(installs).toBe(2);
  await user.click(automatic);
  expect(localStorage.getItem("tellurium.updates.automatic")).toBeNull();
  expect(fetchMock).not.toHaveBeenCalled();
});

describe("public reporting and reader isolation", () => {
  it("keeps date-only source reports free of invented local times", async () => {
    guest = true;
    const sources = storyFixture.sources.map((source) => ({
      ...source,
      date_only: true,
      reported_event_at: "2026-03-17T00:00:00Z",
      event_timing: "date-only" as const,
    }));
    vi.spyOn(api, "story").mockResolvedValue({
      ...storyFixture,
      updated_at: "2026-03-16T00:00:00Z",
      event_at: "2026-03-17T00:00:00Z",
      date_only: true,
      sources,
    });
    vi.spyOn(api, "evidence").mockResolvedValue(sources[0]);
    const { container } = render(<App />);
    await screen.findByRole("heading", { name: storyFixture.title });
    const sidebar = screen.getByRole("complementary");
    await userEvent.click(
      within(sidebar).getAllByRole("button", { name: sources[0].publisher })[0],
    );
    await within(sidebar).findByText(/Date reported by the source/);
    const dates = container.querySelectorAll<HTMLTimeElement>("article time");
    expect(dates.length).toBeGreaterThan(2);
    for (const date of dates) {
      expect(date.dateTime).toMatch(/^\d{4}-\d{2}-\d{2}$/);
      expect(date).not.toHaveAttribute("title");
      expect(date).not.toHaveTextContent(/UTC|\d+:\d+/);
    }
  });
  it("acknowledges the exact rendered revision and retains the change snapshot", async () => {
    render(<App />);
    await screen.findByText(/Reading saved/);
    expect(
      screen.getByRole("heading", { name: storyFixture.title }),
    ).toBeVisible();
    expect(
      screen.getByRole("heading", { name: /what changed/i }),
    ).toBeVisible();
    const reads = fetchMock.mock.calls.filter(
      ([url, init]) => String(url).includes("/read") && init?.method === "PUT",
    );
    expect(reads).toHaveLength(1);
    expect(JSON.parse(String(reads[0][1]?.body))).toEqual({ revision: 2 });
    expect(reads[0][1]?.headers).toMatchObject({ "X-Tellurium-Client": "1" });
    expect(screen.getAllByText("08:15").length).toBeGreaterThan(0);
  });
  it("does not acknowledge reading for guests", async () => {
    guest = true;
    render(<App />);
    await screen.findByText(/Sign in to keep your reading place/);
    expect(
      fetchMock.mock.calls.some(([, init]) => init?.method === "PUT"),
    ).toBe(false);
  });
  it("shows all original subjects in public browsing and never writes a read on the feed", async () => {
    guest = true;
    history.replaceState({}, "", "/");
    render(<App />);
    await screen.findByRole("heading", { name: storyFixture.title, level: 1 });
    expect(screen.getByRole("heading", { name: /canopy plan/i })).toBeVisible();
    expect(
      screen.getByRole("heading", { name: /River observatory/i }),
    ).toBeVisible();
    expect(
      fetchMock.mock.calls.some(([, init]) => init?.method === "PUT"),
    ).toBe(false);
  });
  it("preserves first-visit and acknowledged timeline states", async () => {
    const view = render(<App />);
    await screen.findByText(/Reading saved/);
    view.unmount();
    fetchMock.mockImplementation(async (input, init) =>
      String(input).endsWith("/session")
        ? json({ user: readerFixture })
        : init?.method === "PUT"
          ? new Response(null, { status: 204 })
          : json({ ...storyFixture, read_revision: 2, unread_count: 0 }),
    );
    render(<App />);
    expect(
      await screen.findByRole("heading", { name: "Timeline" }),
    ).toBeVisible();
    expect(screen.queryByText("Since your last reading")).toBeNull();
    expect(await screen.findByText(/Reading saved/)).toHaveClass("sr-only");
  });
  it("retries failed acknowledgement without losing reporting", async () => {
    const base = fetchMock.getMockImplementation()!;
    let fail = true;
    fetchMock.mockImplementation((url, init) =>
      init?.method === "PUT" && fail
        ? Promise.resolve(new Response(null, { status: 503 }))
        : base(url, init),
    );
    render(<App />);
    await screen.findByText("Reading could not be saved.");
    fail = false;
    await userEvent.click(screen.getByRole("button", { name: "Retry saving" }));
    await screen.findByText(/Reading saved/);
    expect(
      screen.getByRole("heading", { name: /what changed/i }),
    ).toBeVisible();
  });
  it("handles unavailable feeds and empty search results without invented reporting", async () => {
    guest = true;
    history.replaceState({}, "", "/search?q=missing");
    const base = fetchMock.getMockImplementation()!;
    let fail = true;
    fetchMock.mockImplementation((url, init) =>
      String(url).includes("/stories?")
        ? fail
          ? Promise.reject(new Error("offline"))
          : Promise.resolve(json({ stories: [] }))
        : base(url, init),
    );
    render(<App />);
    await screen.findByRole("alert");
    fail = false;
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    await screen.findByText("No stories here yet.");
    expect(
      screen.getByText("Try another phrase or choose a different topic."),
    ).toBeVisible();
  });
  it("loads local evidence on demand and treats untrusted strings as text", async () => {
    render(<App />);
    await screen.findByText(/Reading saved/);
    expect(
      fetchMock.mock.calls.some(([url]) => String(url).includes("/evidence/")),
    ).toBe(false);
    fetchMock.mockResolvedValueOnce(
      json({
        ...storyFixture.sources[0],
        title: "<script>untrusted()</script>",
      }),
    );
    await userEvent.click(screen.getByRole("button", { name: /View source/ }));
    await screen.findByText("<script>untrusted()</script>");
    expect(document.querySelector("main script")).toBeNull();
  });
  it("retries an evidence failure independently", async () => {
    render(<App />);
    await screen.findByText(/Reading saved/);
    fetchMock.mockRejectedValueOnce(new Error("failed"));
    await userEvent.click(screen.getByRole("button", { name: /View source/ }));
    const alert = await screen.findByRole("alert");
    await userEvent.click(
      within(alert).getByRole("button", { name: "Try again" }),
    );
    await screen.findByText("Revised timetable bulletin");
  });
  it("gates saved views while preserving public story access", async () => {
    guest = true;
    history.replaceState({}, "", "/saved");
    render(<App />);
    await screen.findByText("Sign in to use this feature");
    expect(
      fetchMock.mock.calls.some(([url]) =>
        String(url).includes("view=bookmarks"),
      ),
    ).toBe(false);
  });
});
describe("adapters and language boundaries", () => {
  it("uses credentialed no-store requests and write guards including logout", async () => {
    await api.logout();
    expect(fetchMock).toHaveBeenLastCalledWith(
      "/api/v1/auth/logout",
      expect.objectContaining({
        method: "POST",
        credentials: "same-origin",
        cache: "no-store",
        headers: { "X-Tellurium-Client": "1" },
      }),
    );
  });
  it("rejects unsafe external destinations", () => {
    expect(externalHref("javascript:alert(1)")).toBeNull();
    expect(externalHref("https://user:secret@example.invalid")).toBeNull();
    expect(externalHref("http://example.invalid")).toBeNull();
    expect(externalHref("https://example.invalid/report")).toBe(
      "https://example.invalid/report",
    );
  });
  it("has a complete bilingual dictionary, plurals and query language", async () => {
    expect(Object.keys(messages.en).sort()).toEqual(
      Object.keys(messages["pt-BR"]).sort(),
    );
    expect(translator("pt-BR")("updates", { n: 2 })).toBe(
      "2 novidades não lidas",
    );
    await api.feed({ lang: "pt-BR", q: "river & harbour", view: "latest" });
    expect(String(fetchMock.mock.calls.at(-1)?.[0])).toContain("lang=pt-BR");
    expect(String(fetchMock.mock.calls.at(-1)?.[0])).toContain(
      "q=river+%26+harbour",
    );
  });
  it("persists only anonymous theme and language choices", async () => {
    guest = true;
    history.replaceState({}, "", "/");
    render(<App />);
    await screen.findByRole("link", { name: "Sign in" });
    await userEvent.selectOptions(
      screen.getByRole("combobox", { name: "Language" }),
      "pt-BR",
    );
    await screen.findByRole("link", { name: "Primeira página" });
    expect(document.documentElement.lang).toBe("pt-BR");
    expect(Object.keys(localStorage).sort()).toEqual([
      "tellurium.locale",
      "tellurium.theme",
    ]);
  });
});
it("starts a first visit with the story and preserves duplicate confirmation as evidence only", async () => {
  const base = fetchMock.getMockImplementation()!;
  fetchMock.mockImplementation((url, init) =>
    String(url).includes("/stories/route-24?")
      ? Promise.resolve(
          json({
            ...storyFixture,
            read_revision: null,
            unread_count: 0,
            timeline: [storyFixture.timeline[1]],
          }),
        )
      : base(url, init),
  );
  render(<App />);
  await screen.findByRole("heading", { name: "Timeline" });
  expect(document.querySelector(".changes")).toBeNull();
  expect(document.querySelectorAll(".timeline li")).toHaveLength(1);
  expect(document.querySelectorAll(".source-item")).toHaveLength(3);
});
it("only offers native terms links for approved sources", async () => {
  history.replaceState({}, "", "/sources");
  vi.stubGlobal("__TAURI__", { core: { invoke: vi.fn() } });
  vi.spyOn(api, "session").mockResolvedValue({ user: null });
  const unapproved = {
    ...sourceFixture,
    id: "discovery",
    name: "Discovery pending",
    review_status: "pending" as const,
    enabled: false,
    terms_url: "https://example.invalid/review",
    license_url: null,
  };
  vi.spyOn(api, "sources").mockResolvedValue({
    sources: [sourceFixture, unapproved],
  });
  render(<App />);
  await screen.findByRole("heading", { name: unapproved.name });
  const approved = screen.getByRole("heading", { name: sourceFixture.name });
  expect(
    within(approved.closest("article")!).getAllByRole("link"),
  ).toHaveLength(2);
  const pending = screen.getByRole("heading", { name: unapproved.name });
  expect(within(pending.closest("article")!).queryByRole("link")).toBeNull();
  expect(screen.getByText(unapproved.terms_url)).toBeVisible();
});
