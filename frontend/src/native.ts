// The browser bundle has no Tauri dependency. Rust owns cookies, news transport
// and the separately configured updater channel.
type UpdateAction =
  | { kind: "status" | "check" | "cancel" }
  | { kind: "install"; version: string };
const updateStatuses = [
  "disabled",
  "idle",
  "current",
  "available",
  "downloading",
  "cancelling",
  "installing",
  "cancelled",
  "offline",
  "failed",
  "unverified",
] as const;
export type DesktopUpdate = {
  status: (typeof updateStatuses)[number];
  channel: string | null;
  version?: string;
  notes?: string;
};

interface NativeCommands {
  invoke(
    command: "api_request",
    data: { path: string; method: string; body: string | null },
  ): Promise<{ status: number; body: string }>;
  invoke(command: "open_external", data: { url: string }): Promise<void>;
  invoke(
    command: "desktop_update",
    data: { action: UpdateAction },
  ): Promise<DesktopUpdate>;
}
declare global {
  interface Window {
    __TAURI__?: { core: NativeCommands };
  }
}

export function desktop() {
  return (
    window.__TAURI__ !== undefined ||
    location.protocol === "tauri:" ||
    location.hostname === "tauri.localhost"
  );
}

export function personalRssHref(locale: "en" | "pt-BR"): string | null {
  return import.meta.env.VITE_PERSONAL_RSS === "true" && !desktop()
    ? `/personal-rss?lang=${locale}`
    : null;
}

const automaticUpdateKey = "tellurium.updates.automatic";
const disabledUpdate: DesktopUpdate = { status: "disabled", channel: null };
export const desktopUpdateEvent = "tellurium-desktop-update";

export function automaticUpdateCheck(): boolean {
  try {
    return localStorage.getItem(automaticUpdateKey) === "true";
  } catch {
    return false;
  }
}

export function saveAutomaticUpdateCheck(enabled: boolean) {
  try {
    if (enabled) localStorage.setItem(automaticUpdateKey, "true");
    else localStorage.removeItem(automaticUpdateKey);
  } catch {
    // The device can still check manually if local storage is unavailable.
  }
}

export async function desktopUpdate(
  action: UpdateAction,
): Promise<DesktopUpdate> {
  const core = window.__TAURI__?.core;
  if (!core) return disabledUpdate;
  const result = await core.invoke("desktop_update", { action });
  if (result?.status === "disabled") return disabledUpdate;
  if (
    typeof result?.channel !== "string" ||
    !updateStatuses.includes(result.status) ||
    (result.status === "available" &&
      (typeof result.version !== "string" || typeof result.notes !== "string"))
  )
    return disabledUpdate;
  return result;
}

let startupCheckStarted = false;
export async function runStartupUpdateCheck() {
  if (!desktop() || startupCheckStarted || !automaticUpdateCheck()) return;
  startupCheckStarted = true;
  try {
    await desktopUpdate({ kind: "check" });
    window.dispatchEvent(new Event(desktopUpdateEvent));
  } catch {
    // An older shell may expose its release notes without an updater command.
  }
}

export async function nativeRequest(
  path: string,
  init?: RequestInit,
): Promise<Response> {
  const core = window.__TAURI__?.core;
  if (!core || (init?.body != null && typeof init.body !== "string")) {
    throw new Error("Unavailable reader transport");
  }
  const reply = await core.invoke("api_request", {
    method: init?.method ?? "GET",
    path,
    body: init?.body ?? null,
  });
  if (
    typeof reply?.body !== "string" ||
    !Number.isInteger(reply.status) ||
    (reply.status >= 300 && reply.status < 400)
  )
    throw new Error("Invalid reader response");
  return new Response(reply.body || null, {
    status: reply.status,
    headers: { "Content-Type": "application/json" },
  });
}

export async function nativeOpen(url: string): Promise<boolean> {
  const core = window.__TAURI__?.core;
  if (!core) return false;
  try {
    await core.invoke("open_external", { url });
    return true;
  } catch {
    return false;
  }
}
