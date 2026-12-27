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
  const [useLocal, setUseLocal] = useState(false);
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
  const selected = useLocal ? local : config;
  const external = selected?.provider === "openai-compatible";
  const canChooseLocal =
    configError || config?.provider === "openai-compatible";
  function switchProvider(localChoice: boolean) {
    setUseLocal(localChoice);
    edit("");
    setStale(false);
  }
  const eligible =
    story.ai_allowed &&
    selected &&
    (!external ||
      (selected.external_enabled &&
        selected.has_key &&
        selected.endpoint &&
        externalHref(selected.endpoint)));
  async function analyze() {
    if (!selected || !consent || !eligible || pending || stale) return;
    // Each authorization is good for one request, including a failed attempt.
    const approvedContext = context.trim();
    setPending(true);
    setConsent(false);
    setContext("");
    setError(false);
    setResult(undefined);
    try {
      const response = await api.analyze(
        story.id,
        {
          context: approvedContext,
          consent: true,
          revision: story.revision,
          provider: selected.provider,
          model: selected.model,
          ...(external && selected.endpoint
            ? { endpoint: selected.endpoint }
            : {}),
        },
        locale,
      );
      const citations = response.evidence_ids;
      if (
        response.provider !== selected.provider ||
        response.model !== selected.model ||
        !Array.isArray(citations) ||
        citations.length === 0 ||
        new Set(citations).size !== citations.length ||
        citations.some(
          (id) => !story.sources.some((source) => source.id === id),
        )
      )
        throw new Error("Unusable interpretation");
      setResult(response);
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
      ) : configError && !useLocal ? (
        <>
          <p role="alert">{t("providerUnavailable")}</p>
          <button className="text-button" onClick={() => switchProvider(true)}>
            {t("chooseLocalAnalysis")}
          </button>
        </>
      ) : !selected ? (
        <p role="status">{t("loading")}</p>
      ) : (
        <>
          <dl className="provider-disclosure">
            <div>
              <dt>{t("provider")}</dt>
              <dd>{selected.provider}</dd>
            </div>
            <div>
              <dt>{t("model")}</dt>
              <dd>{selected.model}</dd>
            </div>
            <div>
              <dt>{t("destination")}</dt>
              <dd id="analysis-destination">
                {external
                  ? (selected.endpoint ?? t("destinationDisabled"))
                  : t("localDestination")}
              </dd>
            </div>
          </dl>
          {canChooseLocal && (!useLocal || !configError) && (
            <button
              className="text-button"
              disabled={pending}
              onClick={() => switchProvider(!useLocal)}
            >
              {t(useLocal ? "chooseConfiguredAnalysis" : "chooseLocalAnalysis")}
            </button>
          )}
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
          {selected.context && (
            <button
              className="text-button"
              disabled={pending}
              onClick={() => edit(selected.context)}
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
              aria-describedby="analysis-destination"
              onChange={(event) => {
                setConsent(event.target.checked);
                setResult(undefined);
                if (!event.target.checked) setContext("");
              }}
            />
            {t(external ? "consent" : "localConsent")}
          </label>
          <button
            className="primary"
            data-action="request-analysis"
            aria-disabled={!consent || pending || !eligible || stale}
            aria-describedby="analysis-destination"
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
          <p className="sr-only" role="status">
            {pending ? t("preparing") : result ? t("analysisReady") : ""}
          </p>
          {result && (
            <div className="analysis-result">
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
