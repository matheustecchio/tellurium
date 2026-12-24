import { useEffect, useState } from "react";
import { api, ApiError, type Story, type Analysis, type Provider } from "./api";
import { useReader } from "./ReaderContext";
import { externalHref } from "./external";
import { Citation } from "./StoryReporting";
import type { Message } from "./i18n";

const samples: Readonly<Record<string, readonly [Message, Message][]>> = {
  transport: [
    ["commuter", "commuterText"],
    ["cyclist", "cyclistText"],
  ],
  climate: [["walker", "walkerText"]],
  science: [["teacher", "teacherText"]],
  economy: [["trader", "traderText"]],
  technology: [["privacy", "privacyText"]],
  culture: [["historian", "historianText"]],
};

const local: Provider = {
  provider: "deterministic",
  model: "local-v1",
  has_key: false,
  context: "",
  endpoint: null,
  storage_available: false,
  external_enabled: false,
};
export function AnalysisPanel({ story }: { story: Story }) {
  const { user, locale, t } = useReader();
  const [config, setConfig] = useState<Provider | null>(user ? null : local);
  const [configError, setConfigError] = useState(false);
  const [context, setContext] = useState("");
  const [consent, setConsent] = useState(false);
  const [result, setResult] = useState<Analysis>();
  const [pending, setPending] = useState(false);
  const [error, setError] = useState(false);
  const [stale, setStale] = useState(false);
  useEffect(() => {
    if (!user) return;
    let active = true;
    api
      .provider()
      .then((value) => {
        if (active) setConfig(value);
      })
      .catch(() => {
        if (active) setConfigError(true);
      });
    return () => {
      active = false;
    };
  }, [user]);
  function edit(value: string) {
    setContext(value);
    setConsent(false);
    setResult(undefined);
    setError(false);
  }
  const external = config?.provider === "openai-compatible";
  const eligible =
    story.ai_allowed &&
    config &&
    (!external ||
      (config.external_enabled &&
        config.has_key &&
        config.endpoint &&
        externalHref(config.endpoint)));
  async function analyze() {
    if (!config || !consent || !eligible || pending) return;
    // Each authorization is good for one request, including a failed attempt.
    const approvedContext = context.trim();
    setPending(true);
    setConsent(false);
    setContext("");
    setError(false);
    setResult(undefined);
    try {
      setResult(
        await api.analyze(
          story.id,
          {
            context: approvedContext,
            consent: true,
            revision: story.revision,
            provider: config.provider,
            model: config.model,
            ...(external && config.endpoint
              ? { endpoint: config.endpoint }
              : {}),
          },
          locale,
        ),
      );
    } catch (failure) {
      setError(true);
      if (failure instanceof ApiError && failure.status === 409) setStale(true);
    } finally {
      setPending(false);
    }
  }
  return (
    <section className="analysis" aria-labelledby="analysis-title">
      <p className="eyebrow">{t("interpretation")}</p>
      <h2 id="analysis-title">{t("analysisTitle")}</h2>
      <p>{t("analysisIntro")}</p>
      {!story.ai_allowed ? (
        <p className="notice-inline">{t("analysisBlocked")}</p>
      ) : configError ? (
        <p role="alert">{t("providerUnavailable")}</p>
      ) : !config ? (
        <p role="status">{t("loading")}</p>
      ) : (
        <>
          <dl className="provider-disclosure">
            <div>
              <dt>{t("provider")}</dt>
              <dd>{config.provider}</dd>
            </div>
            <div>
              <dt>{t("model")}</dt>
              <dd>{config.model}</dd>
            </div>
            <div>
              <dt>{t("destination")}</dt>
              <dd>
                {external
                  ? (config.endpoint ?? t("destinationDisabled"))
                  : t("localDestination")}
              </dd>
            </div>
          </dl>
          {!eligible && <p role="alert">{t("destinationDisabled")}</p>}
          <label htmlFor="analysis-context">{t("optionalContext")}</label>
          <textarea
            id="analysis-context"
            value={context}
            maxLength={2000}
            autoComplete="off"
            spellCheck={false}
            rows={3}
            disabled={pending}
            aria-describedby="context-hint"
            onChange={(event) => edit(event.target.value)}
          />
          <p className="meta" id="context-hint">
            {t("contextHint")}
          </p>
          {config.context && (
            <button
              className="text-button"
              disabled={pending}
              onClick={() => edit(config.context)}
            >
              {t("useProfile")}
            </button>
          )}
          <div className="samples">
            <span>{t("sample")}</span>
            {(samples[story.topic] ?? []).map(([label, hint]) => (
              <button
                key={label}
                disabled={pending}
                onClick={() => edit(t(hint))}
              >
                {t(label)}
              </button>
            ))}
            <button disabled={pending} onClick={() => edit("")}>
              {t("clear")}
            </button>
          </div>
          <label className="consent">
            <input
              type="checkbox"
              checked={consent}
              disabled={pending || !eligible || stale}
              onChange={(event) => {
                setConsent(event.target.checked);
                setResult(undefined);
                if (!event.target.checked) setContext("");
              }}
            />
            {t("consent")}
          </label>
          <button
            className="primary"
            data-action="request-analysis"
            disabled={!consent || pending || !eligible || stale}
            onClick={() => void analyze()}
          >
            {t(pending ? "preparing" : "requestAnalysis")}
          </button>
          {error && (
            <p role="alert">
              {t("analysisError")}{" "}
              {stale && <a href={window.location.pathname}>{t("retry")}</a>}
            </p>
          )}
          {result && (
            <div className="analysis-result" role="status">
              <p className="eyebrow">
                {t("generated")} · {result.provider} / {result.model}
              </p>
              <p className="cited-observation">{result.reporting}</p>
              <p>
                <strong>{t("personalImplication")}</strong> {result.text}
              </p>
              {result.question && (
                <p>
                  <strong>{t("questionToCheck")}</strong> {result.question}
                </p>
              )}
              <p className="meta">
                {t(result.used_context ? "usedContext" : "noContext")}{" "}
                {story.id === "route-24" && t("arrivalUnknown")}
              </p>
              {result.evidence_ids.map((id) => (
                <Citation key={id} id={id} label={t("analysisEvidence")} />
              ))}
            </div>
          )}
        </>
      )}
    </section>
  );
}
