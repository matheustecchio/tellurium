import { useState } from "react";
import { api, type Source } from "./api";
import { useResource } from "./useResource";
import { useReader } from "./ReaderContext";
import { ExternalLink, Loading, Failure } from "./UI";
import { Timestamp } from "./Timestamp";
import { desktop } from "./native";
export function SourcesPage() {
  const { t } = useReader();
  const resource = useResource(api.sources, []);
  return (
    <>
      <header className="page-heading">
        <p className="eyebrow">Tellurium / {t("sources")}</p>
        <h1>{t("sourceRegistry")}</h1>
        <p className="deck">{t("sourceRegistryIntro")}</p>
      </header>
      {resource.loading ? (
        <Loading />
      ) : resource.error ? (
        <Failure retry={resource.retry} />
      ) : (
        <div className="source-register">
          {resource.data?.sources.length ? (
            resource.data.sources.map((source) => (
              <SourceRecord key={source.id} source={source} />
            ))
          ) : (
            <p>{t("noSources")}</p>
          )}
        </div>
      )}
      <p className="meta">{t("adminOnly")}</p>
    </>
  );
}
function SourceRecord({ source }: { source: Source }) {
  const { user, t, locale } = useReader();
  const [enabled, setEnabled] = useState(source.enabled);
  const [pending, setPending] = useState(false);
  const [message, setMessage] = useState(false);
  const [error, setError] = useState(false);
  async function toggle() {
    if (pending) return;
    setPending(true);
    setError(false);
    setMessage(false);
    try {
      await api.source(source.id, !enabled);
      setEnabled(!enabled);
      setMessage(true);
    } catch {
      setError(true);
    } finally {
      setPending(false);
    }
  }
  const sourceLink = (url: string, label: string) =>
    desktop() && source.review_status !== "approved" ? (
      <span className="source-reference">
        {label} · <span>{url}</span>
      </span>
    ) : (
      <ExternalLink url={url}>{label}</ExternalLink>
    );
  const stamp = (value: string | null) =>
    value ? <Timestamp value={value} /> : t("notYet");
  return (
    <article className="source-record" data-source-id={source.id}>
      <div className="section-heading">
        <div>
          <p className="eyebrow">
            {t(source.kind)} · {t(source.review_status)}
          </p>
          <h2>{source.name}</h2>
        </div>
        <span className="intake-state">
          {t(enabled ? "enabled" : "paused")}
        </span>
      </div>
      <p>{source.attribution}</p>
      <div className="source-links">
        {sourceLink(source.terms_url, t("terms"))}
        {source.license_url && sourceLink(source.license_url, t("license"))}
        <span className="meta">
          {t("reviewed")}:{" "}
          {source.reviewed_at
            ? new Intl.DateTimeFormat(locale, {
                dateStyle: "medium",
                timeZone: "UTC",
              }).format(new Date(`${source.reviewed_at}T00:00:00Z`))
            : t("notYet")}
        </span>
      </div>
      <div className="source-facts">
        <section>
          <h3>{t("policy")}</h3>
          <dl>
            {(
              [
                ["storage", source.allow_storage],
                ["display", source.allow_display],
                ["ai", source.allow_ai],
              ] as const
            ).map(([label, allowed]) => (
              <div key={label}>
                <dt>{t(label)}</dt>
                <dd>{t(allowed ? "allowed" : "denied")}</dd>
              </div>
            ))}
          </dl>
        </section>
        <section>
          <h3>{t("health")}</h3>
          <dl>
            <div>
              <dt>{t("lastAttempt")}</dt>
              <dd>{stamp(source.last_attempt_at)}</dd>
            </div>
            <div>
              <dt>{t("lastSuccess")}</dt>
              <dd>{stamp(source.last_success_at)}</dd>
            </div>
            <div>
              <dt>{t("nextAttempt")}</dt>
              <dd>{stamp(source.next_attempt_at)}</dd>
            </div>
            <div>
              <dt>{t("failures")}</dt>
              <dd>{source.failure_count}</dd>
            </div>
            <div>
              <dt>{t("processed")}</dt>
              <dd>{source.items_processed}</dd>
            </div>
          </dl>
          {source.last_error && <p className="meta">{source.last_error}</p>}
        </section>
      </div>
      {user?.is_admin && (
        <button
          aria-disabled={pending}
          disabled={
            !enabled &&
            (source.review_status !== "approved" ||
              !source.allow_display ||
              !source.allow_storage)
          }
          onClick={() => void toggle()}
        >
          {t(enabled ? "pause" : "enable")}
        </button>
      )}
      {message && <p role="status">{t("sourceChanged")}</p>}
      {error && <p role="alert">{t("sourceChangeError")}</p>}
    </article>
  );
}
