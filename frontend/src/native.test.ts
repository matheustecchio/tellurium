import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "./api";
import { openExternal } from "./external";
import { desktop } from "./native";

describe("packaged reader", () => {
  const invoke = vi.fn();
  const fetchWeb = vi.fn();
  const openWeb = vi.fn();
  beforeEach(() => {
    vi.resetAllMocks();
    vi.stubGlobal("fetch", fetchWeb);
    vi.stubGlobal("open", openWeb);
    vi.stubGlobal("__TAURI__", { core: { invoke } });
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    expect(fetchWeb).not.toHaveBeenCalled();
    expect(openWeb).not.toHaveBeenCalled();
  });

  it("only sends the relative route, verb and explicit JSON to the native client", async () => {
    expect(desktop()).toBe(true);
    invoke
      .mockResolvedValueOnce({ status: 200, body: '{"user":null}' })
      .mockResolvedValueOnce({ status: 204, body: "" });
    expect(await api.session()).toEqual({ user: null });
    expect(invoke).toHaveBeenNthCalledWith(1, "api_request", {
      method: "GET",
      path: "/api/v1/session",
      body: null,
    });
    await api.read("route-24", 2);
    expect(invoke).toHaveBeenNthCalledWith(2, "api_request", {
      method: "PUT",
      path: "/api/v1/stories/route-24/read",
      body: '{"revision":2}',
    });
  });
  it("preserves typed server errors but does not expose host errors or follow redirects", async () => {
    invoke
      .mockResolvedValueOnce({
        status: 409,
        body: '{"code":"analysis_changed","message":"hidden"}',
      })
      .mockRejectedValueOnce(new Error("host detail"))
      .mockResolvedValueOnce({ status: 307, body: "" });
    await expect(api.session()).rejects.toMatchObject({
      status: 409,
      code: "analysis_changed",
      message: "Request could not be completed",
    });
    for (let n = 0; n < 2; n++)
      await expect(api.session()).rejects.toMatchObject({
        status: 503,
        code: "unavailable",
      });
    expect(invoke).toHaveBeenCalledTimes(3);
  });
  it("opens only HTTPS through the native link policy, with no browser fallback", async () => {
    expect(await openExternal("javascript:void(0)")).toBe(false);
    expect(invoke).not.toHaveBeenCalled();
    invoke
      .mockRejectedValueOnce(new Error("unknown link"))
      .mockResolvedValueOnce(undefined);
    expect(await openExternal("https://example.invalid/blocked")).toBe(false);
    expect(await openExternal("https://example.invalid/source")).toBe(true);
    expect(invoke).toHaveBeenLastCalledWith("open_external", {
      url: "https://example.invalid/source",
    });
  });
  it("fails closed when the injected bridge is incomplete", async () => {
    vi.stubGlobal("__TAURI__", {});
    await expect(api.session()).rejects.toMatchObject({ status: 503 });
    expect(await openExternal("https://example.invalid/report")).toBe(false);
  });
});
