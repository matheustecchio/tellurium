import { useState, type ReactNode } from "react";
import { api, type Summary } from "./api";
import { useReader } from "./ReaderContext";
import { externalHref, openExternal } from "./external";
import { topicMessage } from "./i18n";
import { Icon } from "./Icon";
export function Loading() {
  const { t } = useReader();
  return (
    <div className="loading" role="status" aria-live="polite">
      <p>{t("loading")}</p>
      <div />
      <div />
    </div>
  );
}
export function Failure({ retry }: { retry: () => void }) {
  const { t } = useReader();
  return (
    <div className="notice" role="alert">
      <h2>{t("unavailable")}</h2>
      <p>{navigator.onLine ? t("error") : t("offline")}</p>
      <button onClick={retry}>{t("retry")}</button>
    </div>
  );
}
export function AccountGate() {
  const { t } = useReader();
  return (
    <section className="notice">
      <h1>{t("accountNeeded")}</h1>
      <p>{t("accountHint")}</p>
      <a className="button primary" href="/login">
        {t("signin")}
      </a>
    </section>
  );
}
export function ExternalLink({
  url,
  children,
}: {
  url: string;
  children: ReactNode;
}) {
  const { t } = useReader();
  const [failed, setFailed] = useState(false);
  const href = externalHref(url);
  return href ? (
    <>
      <a
        className="external-link"
        href={href}
        target="_blank"
        rel="noopener noreferrer"
        onClick={(event) => {
          event.preventDefault();
          void openExternal(href).then((opened) => setFailed(!opened));
        }}
      >
        {children}
        <span className="sr-only"> ({t("newTab")})</span> ↗
      </a>
      {failed && <span role="alert">{t("sourceError")}</span>}
    </>
  ) : (
    <span>{children}</span>
  );
}
// Readers quote this number, for example to an assistant connected to Tellurium.
function StoryNumber({ story }: { story: Pick<Summary, "number"> }) {
  const { readerAppearance } = useReader();
  return readerAppearance.numbers ? (
    <span className="story-number">#{story.number}</span>
  ) : null;
}
// The topic and the number are separate labels. The origin stays plain text.
export function StoryLabels({
  story,
  children,
}: {
  story: Pick<Summary, "number" | "topic" | "synthetic" | "source_kind">;
  children?: ReactNode;
}) {
  const { t } = useReader();
  return (
    <div className="kicker">
      <p className="eyebrow">
        <span className="story-topic">
          <TopicName id={story.topic} />
        </span>{" "}
        <StoryNumber story={story} />
      </p>
      {story.synthetic ? (
        <span className="synthetic">{t("synthetic")}</span>
      ) : (
        story.source_kind === "official" && (
          <span className="synthetic">{t("official")}</span>
        )
      )}
      {children}
    </div>
  );
}
export function TopicName({ id }: { id: string }) {
  const { t } = useReader();
  const message = topicMessage(id);
  return <>{message ? t(message) : id}</>;
}
export function Bookmark({
  story,
  onChange,
}: {
  story: Summary;
  onChange?: () => void;
}) {
  const { user, t } = useReader();
  const [saved, setSaved] = useState(story.bookmarked);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState(false);
  async function toggle() {
    if (pending) return;
    setPending(true);
    setError(false);
    try {
      await api.bookmark(story.id, !saved);
      setSaved(!saved);
      onChange?.();
    } catch {
      setError(true);
    } finally {
      setPending(false);
    }
  }
  return user ? (
    <div className="bookmark">
      <button
        aria-pressed={saved}
        aria-describedby={`title-${story.id}`}
        title={t(saved ? "unsave" : "save")}
        aria-disabled={pending}
        onClick={() => void toggle()}
      >
        <Icon name="bookmark" filled={saved} size={17} />{" "}
        <span>{t(saved ? "unsave" : "save")}</span>
      </button>
      {error && <p role="alert">{t("saveError")}</p>}
    </div>
  ) : (
    <a
      className="quiet-link"
      href="/login"
      title={t("save")}
      aria-describedby={`title-${story.id}`}
    >
      <Icon name="bookmark" size={17} /> <span>{t("save")}</span>
    </a>
  );
}
export function StateLabel({ value }: { value: Summary["latest_status"] }) {
  const { t } = useReader();
  return <span className={`state-label state-${value}`}>{t(value)}</span>;
}
