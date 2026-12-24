import { desktop, nativeOpen } from "./native";
export function externalHref(value: string): string | null {
  try {
    const url = new URL(value);
    return url.protocol === "https:" && !url.username && !url.password
      ? url.href
      : null;
  } catch {
    return null;
  }
}
export async function openExternal(value: string) {
  const href = externalHref(value);
  if (!href) return false;
  if (desktop()) return nativeOpen(href);
  window.open(href, "_blank", "noopener,noreferrer");
  return true;
}
