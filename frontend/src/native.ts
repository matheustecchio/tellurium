// The browser bundle has no Tauri dependency. These are the only commands
// exposed by the packaged reader. The Rust client owns all cookies and origins.
interface NativeCommands {
  invoke(
    command: "api_request",
    data: { path: string; method: string; body: string | null },
  ): Promise<{ status: number; body: string }>;
  invoke(command: "open_external", data: { url: string }): Promise<void>;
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
