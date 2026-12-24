import { beforeEach, afterEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import App from "./App";
import { storyFixture as story } from "./fixtures";
const session = { user: { id: "reader" } };
const fetchMock = vi.fn<typeof fetch>();
const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status });
beforeEach(() => {
  window.history.replaceState({}, "", "/stories/route-24");
  vi.stubGlobal("fetch", fetchMock);
  fetchMock.mockReset();
  fetchMock.mockImplementation(async (input, init) => {
    const path = String(input);
    if (path.endsWith("/session")) return json(session);
    if (init?.method === "PUT") return new Response(null, { status: 204 });
    if (init?.method === "POST")
      return json({
        provider: "deterministic",
        model: "local",
        reporting: "Departure moved from 08:15 to 08:35.",
        question: "Will the connection still be available?",
        text: "Consider checking the timetable; arrival time is unknown.",
        evidence_ids: ["change"],
        used_context: true,
      });
    if (path.includes("/evidence/"))
      return json(story.sources.find((s) => path.endsWith(s.id)));
    return json(path.endsWith("/stories") ? { stories: [story] } : story);
  });
});
afterEach(() => vi.unstubAllGlobals());
describe("editorial reporting", () => {
  it("acknowledges only the exact committed revision and retains its change snapshot", async () => {
    let renderedAtAcknowledgement = false;
    fetchMock.mockImplementation(async (url, init) => {
      if (String(url).endsWith("/session")) return json(session);
      if (init?.method === "PUT") {
        renderedAtAcknowledgement = !!screen.queryByRole("heading", {
          name: story.title,
        });
        expect(init.headers).toMatchObject({ "X-Tellurium-Client": "1" });
        expect(JSON.parse(String(init.body))).toEqual({ revision: 2 });
        return new Response(null, { status: 204 });
      }
      return json(story);
    });
    render(<App />);
    expect(screen.getByRole("status")).toHaveTextContent("Gathering");
    await screen.findByText(/Reading saved/);
    expect(renderedAtAcknowledgement).toBe(true);
    expect(
      screen.getByRole("heading", { name: /what changed/i }),
    ).toBeVisible();
    expect(screen.getAllByText("08:15").length).toBeGreaterThan(0);
    expect(screen.getAllByText("08:35").length).toBeGreaterThan(0);
    expect(
      fetchMock.mock.calls.filter(([, init]) => init?.method === "PUT"),
    ).toHaveLength(1);
  });
  it("keeps the story available to guests without a private write", async () => {
    fetchMock.mockImplementation(async (url) =>
      json(String(url).endsWith("/session") ? { user: null } : story),
    );
    render(<App />);
    await screen.findByText(/Guest reading/);
    expect(
      fetchMock.mock.calls.some(([, init]) => init?.method === "PUT"),
    ).toBe(false);
  });
  it("does not acknowledge the feed and renders only the real story", async () => {
    window.history.replaceState({}, "", "/");
    render(<App />);
    await screen.findByRole("heading", { name: story.title, level: 1 });
    expect(screen.getByText("2 sources · Revision 2")).toBeVisible();
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });
  it("shows a baseline for a first visit and no change after acknowledgement", async () => {
    fetchMock.mockResolvedValueOnce(
      json({ ...story, read_revision: null, unread_count: 0 }),
    );
    const view = render(<App />);
    await screen.findByText("A fresh perspective.");
    view.unmount();
    fetchMock.mockResolvedValueOnce(
      json({ ...story, read_revision: 2, unread_count: 0 }),
    );
    render(<App />);
    await screen.findByText(
      "No new material developments since your last reading.",
    );
    expect(
      screen.getByRole("heading", { name: "The story so far" }),
    ).toBeVisible();
  });
  it("retries a failed reading acknowledgement without losing reporting", async () => {
    let failed = false;
    fetchMock.mockImplementation(async (url, init) => {
      if (String(url).endsWith("/session")) return json(session);
      if (init?.method === "PUT") {
        const status = failed ? 204 : 503;
        failed = true;
        return new Response(null, { status });
      }
      return json(story);
    });
    render(<App />);
    await screen.findByText("Reading could not be saved.");
    await userEvent.click(screen.getByRole("button", { name: "Retry saving" }));
    await screen.findByText(/Reading saved/);
    expect(
      screen.getByRole("heading", { name: /what changed/i }),
    ).toBeVisible();
  });
  it("shows fetch failures, retries, and handles empty data without fabricated news", async () => {
    window.history.replaceState({}, "", "/");
    fetchMock.mockRejectedValueOnce(new TypeError("offline"));
    render(<App />);
    await screen.findByRole("alert");
    fetchMock.mockResolvedValueOnce(json({ stories: [] }));
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    await screen.findByText("No reporting available yet.");
    expect(
      screen.queryByRole("link", { name: "Follow the story" }),
    ).not.toBeInTheDocument();
  });
  it("loads local cited detail on demand and treats evidence as text", async () => {
    render(<App />);
    await screen.findByRole("heading", { name: story.title });
    expect(
      fetchMock.mock.calls.some(([url]) => String(url).includes("/evidence/")),
    ).toBe(false);
    fetchMock.mockResolvedValueOnce(
      json({
        ...story.sources[0],
        title: "<script>untrusted()</script>",
        date_only: true,
        published_at: "2026-03-16T00:00:00Z",
      }),
    );
    await userEvent.click(screen.getByRole("button", { name: /View source/ }));
    await screen.findByText("<script>untrusted()</script>");
    expect(document.querySelector("main script")).toBeNull();
    expect(
      screen.getByText("The revised bulletin confirms the later departure."),
    ).toBeVisible();
    const date = document.querySelector(".source-detail time");
    expect(date).toHaveAttribute("datetime", "2026-03-16");
    expect(date).not.toHaveTextContent("00:00");
    expect(screen.getByText(/Local evidence record/)).toBeVisible();
  });
  it("shows an isolated evidence failure and allows retry", async () => {
    render(<App />);
    await screen.findByText(/Reading saved/);
    fetchMock.mockRejectedValueOnce(new Error("source failed"));
    await userEvent.click(screen.getByRole("button", { name: /View source/ }));
    const alert = await screen.findByRole("alert");
    await userEvent.click(
      within(alert).getByRole("button", { name: "Try again" }),
    );
    await screen.findByText("Revised timetable bulletin");
  });
});
describe("optional interpretation", () => {
  it("sends only editable explicit context after informed consent and resets consent on edit", async () => {
    const storage = vi.spyOn(Storage.prototype, "setItem");
    render(<App />);
    await screen.findByText(/Reading saved/);
    expect(
      fetchMock.mock.calls.some(([, init]) => init?.method === "POST"),
    ).toBe(false);
    await userEvent.click(screen.getByRole("button", { name: "Commuter" }));
    const input = screen.getByRole("textbox", { name: /Your context/ });
    expect(input).toHaveValue(
      "I commute on Route 24 and need to arrive by 09:00.",
    );
    const request = screen.getByRole("button", { name: /Request analysis/ });
    expect(request).toBeDisabled();
    await userEvent.click(screen.getByRole("checkbox"));
    await userEvent.click(request);
    await screen.findByText(/Consider checking/);
    expect(screen.getByText(/Departure moved from/)).toBeVisible();
    expect(screen.getByText(/Will the connection/)).toBeVisible();
    const post = fetchMock.mock.calls.find(
      ([, init]) => init?.method === "POST",
    );
    expect(JSON.parse(String(post?.[1]?.body))).toEqual({
      context: "I commute on Route 24 and need to arrive by 09:00.",
      consent: true,
      revision: 2,
      provider: "deterministic",
      model: "local-v1",
    });
    expect(post?.[1]?.headers).toMatchObject({ "X-Tellurium-Client": "1" });
    expect(screen.getByRole("checkbox")).not.toBeChecked();
    expect(request).toBeDisabled();
    expect(storage).not.toHaveBeenCalled();
    storage.mockRestore();
    await userEvent.type(input, " Please explain.");
    expect(request).toBeDisabled();
    expect(screen.queryByText(/Consider checking/)).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Cyclist" }));
    expect(input).toHaveValue("I cycle to work instead of taking Route 24.");
    expect(screen.getByRole("heading", { name: story.title })).toBeVisible();
  });
  it("permits context-free analysis and recovers from analysis failure", async () => {
    render(<App />);
    await screen.findByText(/Reading saved/);
    await userEvent.click(screen.getByRole("checkbox"));
    fetchMock.mockRejectedValueOnce(new Error("provider failed"));
    await userEvent.click(
      screen.getByRole("button", { name: /Request analysis/ }),
    );
    await screen.findByRole("alert");
    await userEvent.click(screen.getByRole("checkbox"));
    await userEvent.click(
      screen.getByRole("button", { name: /Request analysis/ }),
    );
    await waitFor(() =>
      expect(
        fetchMock.mock.calls.filter(([, init]) => init?.method === "POST"),
      ).toHaveLength(2),
    );
    const post = fetchMock.mock.calls.find(
      ([, init]) => init?.method === "POST",
    );
    expect(JSON.parse(String(post?.[1]?.body))).toEqual({
      context: "",
      consent: true,
      revision: 2,
      provider: "deterministic",
      model: "local-v1",
    });
  });
});
