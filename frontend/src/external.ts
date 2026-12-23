// External navigation is isolated from API transport for the future native host.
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
export function openExternal(value: string) {
  const href = externalHref(value);
  if (href) window.open(href, "_blank", "noopener,noreferrer");
}
