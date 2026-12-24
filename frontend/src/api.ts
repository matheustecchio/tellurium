import type { components, operations } from "./api-schema";
export type Story = components["schemas"]["Story"];
export type Summary = components["schemas"]["StorySummary"];
export type Evidence = components["schemas"]["Evidence"];
export type Analysis = components["schemas"]["Analysis"];
async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`/api/v1${path}`, {
    ...init,
    credentials: "same-origin",
    cache: "no-store",
    redirect: "error",
    headers: {
      ...(init?.body ? { "Content-Type": "application/json" } : {}),
      ...(init?.method && init.method !== "GET"
        ? { "X-Tellurium-Client": "1" }
        : {}),
      ...init?.headers,
    },
  });
  if (!response.ok)
    throw new Error("The service is unavailable. Please try again.");
  return response.status === 204
    ? (undefined as T)
    : (response.json() as Promise<T>);
}
export const api = {
  session: () => request<components["schemas"]["Session"]>("/session"),
  feed: () => request<components["schemas"]["Feed"]>("/stories"),
  story: (id: string) => request<Story>(`/stories/${encodeURIComponent(id)}`),
  evidence: (id: string) =>
    request<Evidence>(`/evidence/${encodeURIComponent(id)}`),
  read: (id: string, revision: number) =>
    request<void>(`/stories/${encodeURIComponent(id)}/read`, {
      method: "PUT",
      body: JSON.stringify({
        revision,
      } satisfies operations["markRead"]["requestBody"]["content"]["application/json"]),
    }),
  analyze: (id: string, input: components["schemas"]["AnalysisRequest"]) =>
    request<Analysis>(`/stories/${encodeURIComponent(id)}/analysis`, {
      method: "POST",
      body: JSON.stringify(input),
    }),
};
