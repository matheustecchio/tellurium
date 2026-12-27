import { desktop, nativeRequest } from "./native";
import type { components, operations } from "./api-schema";
export type Schema<K extends keyof components["schemas"]> =
  components["schemas"][K];
export type Story = Schema<"Story">;
export type Summary = Schema<"StorySummary">;
export type Evidence = Schema<"Evidence">;
export type Analysis = Schema<"Analysis">;
export type User = Schema<"User">;
export type Provider = Schema<"ProviderSettings">;
export type Source = Schema<"Source">;
export type Topic = Schema<"Topic">;
export type Language = "en" | "pt-BR";
export class ApiError extends Error {
  constructor(
    public status: number,
    public code: string,
  ) {
    super("Request could not be completed");
  }
}
// Keep both transports on the same JSON and error-handling path.
export async function webRequest<T>(
  path: string,
  init?: RequestInit,
): Promise<T> {
  const resource = `/api/v1${path}`;
  const response = desktop()
    ? await nativeRequest(resource, init).catch(() => {
        throw new ApiError(503, "unavailable");
      })
    : await fetch(resource, {
        ...init,
        credentials: "same-origin",
        redirect: "error",
        signal: init?.signal ?? AbortSignal.timeout(25000),
        cache: "no-store",
        headers: {
          ...(init?.body ? { "Content-Type": "application/json" } : {}),
          ...(init?.method && init.method !== "GET"
            ? { "X-Tellurium-Client": "1" }
            : {}),
          ...init?.headers,
        },
      });
  if (!response.ok) {
    let code = "unavailable";
    try {
      const problem: unknown = await response.json();
      if (
        problem &&
        typeof problem === "object" &&
        "code" in problem &&
        typeof problem.code === "string"
      )
        code = problem.code;
    } catch {
      /* Never display a raw upstream body. */
    }
    throw new ApiError(response.status, code);
  }
  return response.status === 204
    ? (undefined as T)
    : (response.json() as Promise<T>);
}
function query(input: Record<string, string | number | undefined>) {
  const values = new URLSearchParams();
  for (const [key, value] of Object.entries(input))
    if (value !== undefined && value !== "") values.set(key, String(value));
  return `?${values}`;
}
const write = <T>(path: string, method: string, body?: unknown) =>
  webRequest<T>(path, {
    method,
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  });
export const api = {
  session: () => webRequest<Schema<"Session">>("/session"),
  feed: (input: operations["listStories"]["parameters"]["query"] = {}) =>
    webRequest<Schema<"Feed">>(`/stories${query(input)}`),
  story: (id: string, lang: Language = "en") =>
    webRequest<Story>(`/stories/${encodeURIComponent(id)}${query({ lang })}`),
  evidence: (id: string, lang: Language = "en") =>
    webRequest<Evidence>(
      `/evidence/${encodeURIComponent(id)}${query({ lang })}`,
    ),
  read: (id: string, revision: number) =>
    write<void>(`/stories/${encodeURIComponent(id)}/read`, "PUT", { revision }),
  analyze: (
    id: string,
    input: Schema<"AnalysisRequest">,
    lang: Language = "en",
    signal?: AbortSignal,
  ) =>
    webRequest<Analysis>(
      `/stories/${encodeURIComponent(id)}/analysis${query({ lang })}`,
      {
        method: "POST",
        body: JSON.stringify(input),
        signal: signal
          ? AbortSignal.any([signal, AbortSignal.timeout(25000)])
          : undefined,
      },
    ),
  login: (input: Schema<"Credentials">) =>
    write<User>("/auth/login", "POST", input),
  register: (input: Schema<"Registration">) =>
    write<User | Schema<"VerificationPending">>(
      "/auth/register",
      "POST",
      input,
    ),
  accountOptions: () => webRequest<Schema<"AccountOptions">>("/auth/options"),
  verifyContact: (input: Schema<"VerifyContact">) =>
    write<User>("/auth/verify", "POST", input),
  requestRecovery: (input: Schema<"RecoveryContact">) =>
    write<void>("/auth/recover", "POST", input),
  resetPassword: (input: Schema<"RecoverPassword">) =>
    write<void>("/auth/reset", "POST", input),
  changePassword: (input: Schema<"ChangePassword">) =>
    write<void>("/account/password", "POST", input),
  sessions: () => webRequest<Schema<"AccountSessions">>("/account/sessions"),
  revokeOthers: (input: Schema<"PasswordProof">) =>
    write<void>("/account/sessions/revoke-others", "POST", input),
  exportAccount: (input: Schema<"PasswordProof">) =>
    write<Schema<"AccountExport">>("/account/export", "POST", input),
  deleteAccount: (input: Schema<"DeleteAccount">) =>
    write<void>("/account", "DELETE", input),
  logout: () => write<void>("/auth/logout", "POST"),
  account: (input: Schema<"Preferences">) =>
    write<User>("/account", "PUT", input),
  topics: (lang: Language) =>
    webRequest<{ topics: Topic[] }>(`/topics${query({ lang })}`),
  follow: (id: string, enabled: boolean) =>
    write<void>(`/topics/${encodeURIComponent(id)}/follow`, "PUT", { enabled }),
  bookmark: (id: string, enabled: boolean) =>
    write<void>(`/stories/${encodeURIComponent(id)}/bookmark`, "PUT", {
      enabled,
    }),
  sources: () => webRequest<{ sources: Source[] }>("/sources"),
  source: (id: string, enabled: boolean) =>
    write<void>(`/sources/${encodeURIComponent(id)}`, "PUT", { enabled }),
  provider: () => webRequest<Provider>("/provider"),
  saveProvider: (input: Schema<"ProviderInput">) =>
    write<Provider>("/provider", "PUT", input),
  clearProvider: () => write<void>("/provider", "DELETE"),
};
