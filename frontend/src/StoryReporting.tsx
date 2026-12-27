import { useEffect, useState, useId } from "react";
import { api, type Story, type Evidence } from "./api";
import { useReader } from "./ReaderContext";
import { ExternalLink } from "./UI";
import { Timestamp } from "./Timestamp";
export function ReadNotice({ story }: { story: Story }) {
  const { user, t } = useReader();
  const [state, setState] = useState<"saving" | "saved" | "failed">("saving");
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (!user) return;
    let active = true;
    api
      .read(story.id, story.revision)
      .then(() => {
        if (active) setState("saved");
      })
      .catch(() => {
        if (active) setState("failed");
      });
    return () => {
      active = false;
    };
  }, [user, story.id, story.revision, attempt]);
  return (
    <p className="read-status" role="status">
      {t(
        !user
          ? "guestRead"
          : state === "saved"
            ? "readSaved"
            : state === "failed"
              ? "readFailed"
              : "savingRead",
      )}{" "}
      {user && state === "failed" && (
        <button onClick={() => setAttempt((a) => a + 1)}>
          {t("retryRead")}
        </button>
      )}
    </p>
  );
}
export function Citation({ id, label }: { id: string; label?: string }) {
  const { locale, t } = useReader();
  const [open, setOpen] = useState(false);
  const [source, setSource] = useState<Evidence>();
  const [error, setError] = useState(false);
  const [pending, setPending] = useState(false);
  const region = useId();
  async function load() {
    setPending(true);
    setError(false);
    setOpen(true);
    try {
      setSource(await api.evidence(id, locale));
    } catch {
      setError(true);
    } finally {
      setPending(false);
    }
  }
  return (
    <div className="citation">
      <button
        className="text-button"
        aria-expanded={open}
        aria-controls={region}
        onClick={() => (open ? setOpen(false) : void load())}
      >
        {label ?? t("viewSource")}{" "}
        <span aria-hidden="true">{open ? "−" : "↗"}</span>
      </button>
      <p className="sr-only" role="status">
        {open &&
          (pending
            ? t("loading")
            : source && !error
              ? t("sourceReady", { publisher: source.publisher })
              : "")}
      </p>
      <div
        className={open ? "source-detail" : undefined}
        id={region}
        hidden={!open}
      >
        {pending ? (
          <p aria-hidden="true">{t("loading")}</p>
        ) : error ? (
          <p role="alert">
            {t("sourceError")}{" "}
            <button onClick={() => void load()}>{t("retry")}</button>
          </p>
        ) : (
          source && (
            <>
              <h3>{source.publisher}</h3>
              <p>{source.title}</p>
              {source.observation && <p>{source.observation}</p>}
              <p>{source.attribution}</p>
              <small>
                {t("published")}{" "}
                <Timestamp
                  value={source.published_at}
                  dateOnly={source.date_only}
                />
              </small>
              <p className="meta">
                {t("localEvidence")} · {source.id}
              </p>
              {!source.url.startsWith("/api/v1/evidence/") && (
                <ExternalLink url={source.url}>
                  {t("openOriginal")}
                </ExternalLink>
              )}
            </>
          )
        )}
      </div>
    </div>
  );
}
export function ValueChange({
  previous,
  value,
}: {
  previous: string | null;
  value: string;
}) {
  const { t } = useReader();
  return (
    <p className="value-change">
      <span className="sr-only">
        {previous === null
          ? t("reportedValue", { value })
          : t("beforeAfterValues", { previous, value })}
      </span>
      <span aria-hidden="true">
        {previous !== null && (
          <>
            <span className="old-value">{previous}</span> →{" "}
          </>
        )}
        <strong>{value}</strong>
      </span>
    </p>
  );
}
export function Timeline({ story }: { story: Story }) {
  const { t } = useReader();
  return (
    <section aria-labelledby="timeline-title">
      <div className="section-heading">
        <h2 id="timeline-title">{t("timeline")}</h2>
        <span>{t("latestFirst")}</span>
      </div>
      {story.timeline.length === 0 && <p>{t("noTimeline")}</p>}
      <ol className="timeline">
        {story.timeline.map((item) => (
          <li key={item.revision}>
            <div className="meta">
              <Timestamp
                value={item.occurred_at}
                dateOnly={
                  story.sources.find((s) => s.id === item.evidence_id)
                    ?.date_only
                }
              />{" "}
              · {t(item.status)}
            </div>
            <h3>{item.title}</h3>
            <p>{item.detail}</p>
            <ValueChange
              previous={item.previous_value}
              value={item.new_value}
            />
            <Citation
              id={item.evidence_id}
              label={
                story.sources.find((s) => s.id === item.evidence_id)?.publisher
              }
            />
          </li>
        ))}
      </ol>
    </section>
  );
}
