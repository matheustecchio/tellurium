import { useState, type FormEvent } from "react";
import { api, ApiError, type Provider, type Schema } from "./api";
import { useReader } from "./ReaderContext";
import { useResource } from "./useResource";
import { Failure, Loading } from "./UI";
export function ProviderPage() {
  const resource = useResource(api.provider, []);
  return resource.loading ? (
    <Loading />
  ) : resource.error ? (
    <ProviderFailure error={resource.error} retry={resource.retry} />
  ) : resource.data ? (
    <ProviderForm initial={resource.data} />
  ) : null;
}
// A key or destination change can make encrypted settings unreadable. DELETE
// requires an authenticated reader but never requires decryption of the old key.
function ProviderFailure({
  error,
  retry,
}: {
  error: unknown;
  retry: () => void;
}) {
  const { t } = useReader();
  const [confirm, setConfirm] = useState(false);
  const [state, setState] = useState<"idle" | "deleting" | "failed">("idle");
  if (
    !(error instanceof ApiError) ||
    !["provider_unavailable", "provider_disabled"].includes(error.code)
  )
    return <Failure retry={retry} />;
  async function revoke() {
    if (!confirm || state === "deleting") return;
    setState("deleting");
    try {
      await api.clearProvider();
      retry();
    } catch {
      setState("failed");
      setConfirm(false);
    }
  }
  return (
    <section className="settings-paper">
      <h1>{t("providerUnavailable")}</h1>
      <p>{t("recoveryHint")}</p>
      <button
        className="text-button"
        disabled={state === "deleting"}
        onClick={retry}
      >
        {t("retry")}
      </button>
      <label className="consent">
        <input
          type="checkbox"
          checked={confirm}
          disabled={state === "deleting"}
          onChange={(event) => setConfirm(event.target.checked)}
        />
        {t("confirmRecovery")}
      </label>
      <button
        type="button"
        disabled={!confirm || state === "deleting"}
        onClick={() => void revoke()}
      >
        {t("removeProvider")}
      </button>
      {state === "failed" && <p role="alert">{t("saveError")}</p>}
    </section>
  );
}

function ProviderForm({ initial }: { initial: Provider }) {
  const { t } = useReader();
  const [config, setConfig] = useState(initial);
  const [provider, setProvider] = useState(initial.provider);
  const [model, setModel] = useState(initial.model);
  const [key, setKey] = useState("");
  const [context, setContext] = useState(initial.context);
  const [pending, setPending] = useState(false);
  const [message, setMessage] = useState<"providerSaved" | "providerCleared">();
  const [error, setError] = useState(false);
  function adopt(next: Provider) {
    setConfig(next);
    setProvider(next.provider);
    setModel(next.model);
    setContext(next.context);
    setKey("");
  }
  async function save(event: FormEvent) {
    event.preventDefault();
    if (pending) return;
    setPending(true);
    setMessage(undefined);
    setError(false);
    const input: Schema<"ProviderInput"> = {
      provider,
      model,
      ...(config.storage_available
        ? { context, ...(key ? { api_key: key } : {}) }
        : {}),
    };
    setKey("");
    try {
      adopt(await api.saveProvider(input));
      setMessage("providerSaved");
    } catch {
      setError(true);
    } finally {
      setPending(false);
    }
  }
  async function clear() {
    if (pending) return;
    setPending(true);
    setMessage(undefined);
    setError(false);
    setKey("");
    setContext("");
    try {
      await api.clearProvider();
      adopt({
        ...config,
        provider: "deterministic",
        model: "local-v1",
        context: "",
        has_key: false,
        endpoint: null,
      });
      adopt(await api.provider());
      setMessage("providerCleared");
    } catch {
      setError(true);
    } finally {
      setPending(false);
    }
  }
  return (
    <div className="settings-paper">
      <header className="page-heading">
        <a className="back-link" href="/settings">
          ← {t("settings")}
        </a>
        <h1>{t("profile")}</h1>
        <p className="deck">{t("profileIntro")}</p>
      </header>
      {!config.storage_available && (
        <p className="notice-inline">{t("storageUnavailable")}</p>
      )}
      {!config.external_enabled && (
        <p className="meta">{t("externalDisabled")}</p>
      )}
      <form onSubmit={(event) => void save(event)}>
        <label htmlFor="provider">{t("provider")}</label>
        <select
          id="provider"
          disabled={pending}
          value={provider}
          onChange={(event) => {
            const value = event.target.value as Provider["provider"];
            setProvider(value);
            setModel(value === "deterministic" ? "local-v1" : "");
            setKey("");
            setMessage(undefined);
          }}
        >
          <option value="deterministic">deterministic</option>
          <option
            value="openai-compatible"
            disabled={!config.storage_available || !config.external_enabled}
          >
            openai-compatible
          </option>
        </select>
        <label htmlFor="model">{t("model")}</label>
        <input
          id="model"
          value={model}
          minLength={1}
          maxLength={120}
          required
          disabled={pending}
          onChange={(event) => setModel(event.target.value)}
        />
        <p className="meta">
          {t("destination")}:{" "}
          {provider === "deterministic"
            ? t("localDestination")
            : (config.endpoint ?? t("destinationDisabled"))}
        </p>
        <label htmlFor="api-key">{t("apiKey")}</label>
        <input
          id="api-key"
          type="password"
          autoComplete="off"
          value={key}
          maxLength={4096}
          disabled={
            pending || !config.storage_available || provider === "deterministic"
          }
          onChange={(event) => setKey(event.target.value)}
          aria-describedby="key-hint"
        />
        <p id="key-hint" className="meta">
          {t("keyHint")} {t(config.has_key ? "hasKey" : "noKey")}
        </p>
        <label htmlFor="profile-context">{t("savedContext")}</label>
        <textarea
          id="profile-context"
          autoComplete="off"
          spellCheck={false}
          value={context}
          maxLength={2000}
          rows={5}
          disabled={pending || !config.storage_available}
          onChange={(event) => setContext(event.target.value)}
        />
        <p className="meta">{t("noHistoryAssumed")}</p>
        <div className="form-actions">
          <button className="primary" aria-disabled={pending}>
            {t(pending ? "busy" : "saveProvider")}
          </button>
          <button
            type="button"
            aria-disabled={pending}
            onClick={() => void clear()}
          >
            {t("removeProvider")}
          </button>
        </div>
        {message && <p role="status">{t(message)}</p>}
        {error && <p role="alert">{t("saveError")}</p>}
      </form>
    </div>
  );
}
