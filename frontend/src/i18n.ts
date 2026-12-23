// Centralized UI copy and Intl formatters are the locale boundary. API reporting remains verbatim.
export const locale = "en-GB";
export const copy = {
  tagline: "Beyond the headlines.",
  loading: "Gathering the latest reporting…",
  retry: "Try again",
  empty: "No stories yet. Reporting will appear here when it is available.",
  error:
    "We could not load the reporting. Check your connection and try again.",
};
export const date = (value: string) =>
  new Intl.DateTimeFormat(locale, {
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  }).format(new Date(value));
export const time = (value: string) =>
  new Intl.DateTimeFormat(locale, {
    hour: "2-digit",
    minute: "2-digit",
    timeZone: "UTC",
  }).format(new Date(value));
