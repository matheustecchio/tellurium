import { useState } from "react";
import { api } from "./api";
import { useResource } from "./useResource";
import { useReader } from "./ReaderContext";
import {
  Loading,
  Failure,
  AccountGate,
  TopicName,
  Bookmark,
  StateLabel,
} from "./UI";
import { Timestamp } from "./Timestamp";
import { EditorialArt } from "./EditorialArt";
import type { Summary } from "./api";
import { Icon } from "./Icon";
type View =
  "home" | "latest" | "following" | "bookmarks" | "history" | "updates";

function StoryMeta({ story }: { story: Summary }) {
  const { t } = useReader();
  return (
    <div className="story-meta">
      <span>
        <span className="sr-only">{t("updated")} </span>
        <Timestamp
          value={story.updated_at}
          dateOnly={story.date_only}
          relative
        />
      </span>
      <span>
        {t(story.source_count === 1 ? "oneSource" : "sourceCount", {
          n: story.source_count,
        })}
      </span>
      <StateLabel value={story.latest_status} />
      {story.read_at && (
        <span className="last-read">
          {t("readAt")} <Timestamp value={story.read_at} relative />
        </span>
      )}
    </div>
  );
}

function Kicker({ story }: { story: Summary }) {
  const { t } = useReader();
  return (
    <div className="kicker">
      <p className="eyebrow">
        <TopicName id={story.topic} />
        {story.source_kind === "official" && <> · {t("official")}</>}
      </p>
      {story.synthetic && <span className="synthetic">{t("synthetic")}</span>}
      {story.unread_count > 0 && (
        <strong className="update-count">
          {t(story.unread_count === 1 ? "oneUpdate" : "updates", {
            n: story.unread_count,
          })}
        </strong>
      )}
    </div>
  );
}

const storyPath = (story: Summary) =>
  "/stories/" + encodeURIComponent(story.id);

function Lead({ story }: { story: Summary }) {
  const { t } = useReader();
  return (
    <article className="lead" data-story-id={story.id}>
      <div className="lead-main">
        {story.synthetic && <EditorialArt id={story.id} topic={story.topic} />}
        <Kicker story={story} />
        <h1 id={`title-${story.id}`}>
          <a href={storyPath(story)}>{story.title}</a>
        </h1>
      </div>
      <p className="deck">{story.summary}</p>
      <StoryMeta story={story} />
      <div className="lead-actions">
        <a className="read-link" href={storyPath(story)}>
          {t("readStory")} <Icon name="next" />
        </a>
        <Bookmark story={story} />
      </div>
    </article>
  );
}

function StoryCard({
  story,
  compact = false,
  onBookmarkChange,
}: {
  story: Summary;
  compact?: boolean;
  onBookmarkChange?: () => void;
}) {
  const { t } = useReader();
  return (
    <article
      className={
        "story-card" +
        (compact ? " compact" : "") +
        (story.synthetic ? "" : " story-observation")
      }
      data-story-id={story.id}
    >
      <div className="card-heading">
        {story.synthetic && <EditorialArt id={story.id} topic={story.topic} />}
        <Kicker story={story} />
        <h2 id={`title-${story.id}`}>
          <a href={storyPath(story)}>{story.title}</a>
        </h2>
        {!story.synthetic && story.event_at && (
          <p className="meta observation-time">
            {t("event")}{" "}
            <Timestamp value={story.event_at} dateOnly={story.date_only} />
          </p>
        )}
      </div>
      <p>{story.summary}</p>
      <div className="card-footer">
        <StoryMeta story={story} />
        <Bookmark story={story} onChange={onBookmarkChange} />
      </div>
    </article>
  );
}
const pageSize = 12;
const lastOffset = Math.floor(10000 / pageSize) * pageSize;

export function Home({
  view = "home",
  topic,
  search = false,
}: {
  view?: View;
  topic?: string;
  search?: boolean;
}) {
  const { user, locale, t } = useReader();
  const params = new URLSearchParams(location.search);
  const q = params.get("q")?.slice(0, 120) ?? "";
  const selectedTopic = topic ?? params.get("topic") ?? "";
  const requestedOffset = Number(params.get("offset"));
  const offset =
    Number.isSafeInteger(requestedOffset) && requestedOffset > 0
      ? Math.min(lastOffset, Math.floor(requestedOffset / pageSize) * pageSize)
      : 0;
  const [term, setTerm] = useState(q);
  const personal = ["following", "bookmarks", "history", "updates"].includes(
    view,
  );
  const resource = useResource(
    () =>
      personal && !user
        ? Promise.resolve({ stories: [] })
        : api.feed({
            lang: locale,
            view,
            q,
            topic: selectedTopic,
            limit: pageSize + 1,
            offset,
          }),
    [locale, user?.id, view, q, selectedTopic, offset],
  );
  const pageStories = resource.data?.stories.slice(0, pageSize) ?? [];
  const hasNext =
    (resource.data?.stories.length ?? 0) > pageSize && offset < lastOffset;
  const title = search ? (
    t("searchFor")
  ) : topic ? (
    <TopicName id={topic} />
  ) : (
    t(
      view === "home"
        ? user
          ? "forYou"
          : "front"
        : view === "updates"
          ? "readerUpdates"
          : view === "bookmarks"
            ? "saved"
            : view,
    )
  );
  function pageLink(next: number) {
    const values = new URLSearchParams(location.search);
    values.set("offset", String(next));
    return `${location.pathname}?${values}`;
  }
  if (personal && !user) return <AccountGate />;
  return (
    <>
      {view === "home" && !topic && !search && (
        <div className="edition-line">
          <span className="edition-title">
            {user ? t("forYou") : t("editionDate")}
          </span>
          <time>
            {new Intl.DateTimeFormat(locale === "en" ? "en-GB" : locale, {
              weekday: "long",
              day: "numeric",
              month: "long",
              year: "numeric",
            }).format(new Date())}
          </time>
          {user && (
            <a href="/updates">
              <Icon name="updates" size={16} /> {t("allUpdates")}
            </a>
          )}
        </div>
      )}
      {(view !== "home" || topic || search) && (
        <header className="page-heading">
          <p className="eyebrow">Tellurium / {t("reporting")}</p>
          <h1>{title}</h1>
          {view === "updates" && <p className="deck">{t("updatesIntro")}</p>}
        </header>
      )}
      {search && (
        <form
          className="search-form"
          action="/search"
          role="search"
          onSubmit={(event) => {
            event.preventDefault();
            const form = new FormData(event.currentTarget);
            const query = new URLSearchParams({
              q: term.trim(),
              topic: String(form.get("topic") ?? ""),
            });
            location.assign("/search?" + query);
          }}
        >
          <label className="sr-only" htmlFor="search-q">
            {t("search")}
          </label>
          <input
            id="search-q"
            name="q"
            type="search"
            value={term}
            maxLength={120}
            placeholder={t("searchPlaceholder")}
            onChange={(event) => setTerm(event.target.value)}
          />
          <label className="sr-only" htmlFor="search-topic">
            {t("topics")}
          </label>
          <select id="search-topic" name="topic" defaultValue={selectedTopic}>
            <option value="">{t("allTopics")}</option>
            {[
              "transport",
              "climate",
              "economy",
              "culture",
              "technology",
              "science",
            ].map((id) => (
              <option key={id} value={id}>
                {t(id as "transport")}
              </option>
            ))}
          </select>
          <button className="primary">{t("search")}</button>
        </form>
      )}
      {search && q && (
        <p className="search-summary">{t("resultsFor", { q })}</p>
      )}
      {resource.loading ? (
        <Loading />
      ) : resource.error ? (
        <Failure retry={resource.retry} />
      ) : !pageStories.length ? (
        <div className="notice" role="status">
          <h2>{t("empty")}</h2>
          <p>
            {t(
              search
                ? "emptySearch"
                : view === "bookmarks"
                  ? "emptySaved"
                  : view === "history"
                    ? "emptyHistory"
                    : view === "updates"
                      ? "emptyUpdates"
                      : view === "following"
                        ? "emptyFollowing"
                        : "emptyHome",
            )}
          </p>
          {offset > 0 && (
            <a className="button" href={pageLink(offset - pageSize)}>
              {t("previous")}
            </a>
          )}
          {view === "following" && (
            <a href="/topics" className="text-button">
              {t("topics")} →
            </a>
          )}
        </div>
      ) : (
        <>
          {view === "home" && !search && !topic ? (
            <>
              <div className="front-grid">
                <Lead story={pageStories[0]} />
                <aside className="latest">
                  <h2>{t("recent")}</h2>
                  {pageStories.slice(1, 4).map((story) => (
                    <StoryCard key={story.id} story={story} compact />
                  ))}
                  {pageStories.length === 1 && (
                    <p>
                      <a href="/sources">{t("sourceRegistry")} →</a>
                    </p>
                  )}
                </aside>
              </div>
              {pageStories.length > 4 && (
                <section className="more-stories">
                  <h2>{t("moreStories")}</h2>
                  <div className="story-cards">
                    {pageStories.slice(4).map((story) => (
                      <StoryCard key={story.id} story={story} />
                    ))}
                  </div>
                </section>
              )}
            </>
          ) : (
            <div className="story-cards">
              {pageStories.map((story) => (
                <StoryCard
                  key={story.id}
                  story={story}
                  onBookmarkChange={
                    view === "bookmarks" ? resource.retry : undefined
                  }
                />
              ))}
            </div>
          )}
          <nav
            className="pagination"
            aria-label={t("page", { n: offset / pageSize + 1 })}
          >
            {offset > 0 && (
              <a className="button" href={pageLink(offset - pageSize)}>
                {t("previous")}
              </a>
            )}
            <span>{t("page", { n: offset / pageSize + 1 })}</span>
            {hasNext && (
              <a className="button" href={pageLink(offset + pageSize)}>
                {t("next")}
              </a>
            )}
          </nav>
        </>
      )}
    </>
  );
}
