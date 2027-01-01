import { useEffect, useRef, useState } from "react";
import {
  api,
  ApiError,
  type Story,
  type Analysis,
  type Provider,
  type Schema,
} from "./api";
import { useReader } from "./ReaderContext";
import { externalHref } from "./external";
import { Citation } from "./StoryReporting";
import { NoteExcerpt, maxContext } from "./NoteExcerpt";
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

type Choice = Pick<Provider, "model" | "endpoint" | "context"> & {
  provider: NonNullable<Schema<"AnalysisRequest">["provider"]>;
};
const local = {
  provider: "deterministic",
  model: "local-v1",
  has_key: false,
  context: "",
  endpoint: null,
  storage_available: false,
  external_enabled: false,
} as const satisfies Provider;
const runtimeErrors: Record<string, Message> = {
  local_model_missing: "localModelMissing",
  local_runtime_timeout: "localRuntimeTimeout",
  provider_unavailable: "localRuntimeUnavailable",
  invalid_provider_response: "localRuntimeFormat",
  rate_limited: "localRuntimeBusy",
};
export function AnalysisPanel({ story }: { story: Story }) {
  const { user, locale, t } = useReader();
  const [config, setConfig] = useState<Provider | null>(user ? null : local);
  const [configError, setConfigError] = useState(false);
  const [choice, setChoice] = useState<
    "configured" | "deterministic" | "runtime"
  >("configured");
  const [context, setContext] = useState("");
  const [consent, setConsent] = useState(false);
  const [result, setResult] = useState<Analysis>();
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<Message>();
  const [stale, setStale] = useState(false);
  const activeRequest = useRef<AbortController | null>(null);
  const editor = useRef<HTMLTextAreaElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const [pickerVersion, setPickerVersion] = useState(0);
  useEffect(() => () => activeRequest.current?.abort(), []);
  // The pressed switch button is removed; move on to the request it changed.
  const switched = useRef(false);
  useEffect(() => {
    if (!switched.current) return;
    switched.current = false;
    trigger.current?.focus();
  }, [choice]);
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
    setError(undefined);
  }
  const runtime = config?.local_runtime;
  const selected: Choice | null =
    choice === "runtime" && runtime
      ? { provider: "local-runtime", ...runtime, context: "" }
      : choice === "deterministic"
        ? local
        : config;
  const useRuntime = selected?.provider === "local-runtime";
  const external = selected?.provider === "openai-compatible";
  const canChooseLocal =
    configError || config?.provider === "openai-compatible" || useRuntime;
  function switchProvider(value: typeof choice) {
    switched.current = true;
    setChoice(value);
    edit("");
    setStale(false);
  }
  const eligible =
    story.ai_allowed &&
    selected &&
    (!external ||
      (config?.external_enabled &&
        config.has_key &&
        selected.endpoint &&
        externalHref(selected.endpoint)));
  async function analyze() {
    if (!selected || !consent || !eligible || activeRequest.current || stale)
      return;
    // Each authorization is good for one request, including a failed attempt.
    const approvedContext = context;
    const request = new AbortController();
    activeRequest.current = request;
    setPending(true);
    setConsent(false);
    setContext("");
    setPickerVersion((version) => version + 1);
    setError(undefined);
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
          ...((external || useRuntime) && selected.endpoint
            ? { endpoint: selected.endpoint }
            : {}),
        },
        locale,
        request.signal,
      );
      if (request.signal.aborted) return;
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
      if (request.signal.aborted) return;
      setError(
        useRuntime && failure instanceof ApiError
          ? (runtimeErrors[failure.code] ?? "analysisError")
          : "analysisError",
      );
      if (failure instanceof ApiError && failure.status === 409) setStale(true);
    } finally {
      if (activeRequest.current === request) {
        activeRequest.current = null;
        setPending(false);
      }
    }
  }
  function cancel() {
    activeRequest.current?.abort();
    activeRequest.current = null;
    setPending(false);
    setError("analysisCancelled");
    trigger.current?.focus();
  }
  return (
    <section className="analysis" aria-labelledby="analysis-title">
      <p className="eyebrow">{t("interpretation")}</p>
      <h2 id="analysis-title">{t("analysisTitle")}</h2>
      <p>{t("analysisIntro")}</p>
      {!story.ai_allowed ? (
        <p className="notice-inline">{t("analysisBlocked")}</p>
      ) : configError && choice === "configured" ? (
        <>
          <p role="alert">{t("providerUnavailable")}</p>
          <button
            className="text-button"
            onClick={() => switchProvider("deterministic")}
          >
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
                {external || useRuntime
                  ? (selected.endpoint ?? t("destinationDisabled"))
                  : t("localDestination")}
              </dd>
            </div>
          </dl>
          {canChooseLocal && choice === "configured" && (
            <button
              className="text-button"
              disabled={pending}
              onClick={() => switchProvider("deterministic")}
            >
              {t("chooseLocalAnalysis")}
            </button>
          )}
          {choice !== "configured" && config && (
            <button
              className="text-button"
              disabled={pending}
              onClick={() => switchProvider("configured")}
            >
              {t("chooseConfiguredAnalysis")}
            </button>
          )}
          {runtime && !useRuntime && (
            <button
              className="text-button"
              disabled={pending}
              onClick={() => switchProvider("runtime")}
            >
              {t("chooseLocalRuntime")}
            </button>
          )}
          {useRuntime && <p className="meta">{t("localRuntimeDisclosure")}</p>}
          {!eligible && <p role="alert">{t("destinationDisabled")}</p>}
          <NoteExcerpt
            key={`${choice}:${pickerVersion}`}
            disabled={pending || !eligible || stale}
            onChoose={() => edit("")}
            onApply={(value) => {
              edit(value);
              editor.current?.focus();
            }}
          />
          <label htmlFor="analysis-context">{t("optionalContext")}</label>
          <textarea
            ref={editor}
            id="analysis-context"
            value={context}
            maxLength={maxContext}
            autoComplete="off"
            spellCheck={false}
            rows={3}
            disabled={pending}
            aria-describedby="context-hint context-count analysis-destination"
            onChange={(event) => edit(event.target.value)}
          />
          <p className="meta" id="context-hint">
            {t("contextHint")}
          </p>
          <p className="meta" id="context-count">
            {context.length} / {maxContext} {t("excerptCharacters")}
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
                if (!event.target.checked) {
                  setContext("");
                  setPickerVersion((version) => version + 1);
                }
              }}
            />
            {t(
              useRuntime
                ? "runtimeConsent"
                : external
                  ? "consent"
                  : "localConsent",
            )}
          </label>
          <button
            ref={trigger}
            className="primary"
            data-action="request-analysis"
            aria-disabled={!consent || pending || !eligible || stale}
            aria-describedby="analysis-destination"
            onClick={() => void analyze()}
          >
            {t(pending ? "preparing" : "requestAnalysis")}
          </button>
          {pending && (
            <button className="text-button" onClick={cancel}>
              {t("cancelAnalysis")}
            </button>
          )}
          {error && (
            <p role="alert">
              {t(error)}{" "}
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
