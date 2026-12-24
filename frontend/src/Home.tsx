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
type View = "home" | "latest" | "following" | "bookmarks" | "history";
function StoryMeta({ story }: { story: Summary }) {
  const { t } = useReader();
  return (
    <div className="story-meta">
      <span>
        {t(story.source_count === 1 ? "oneSource" : "sourceCount", {
          n: story.source_count,
        })}
      </span>
      {story.unread_count > 0 && (
        <strong>
          {t(story.unread_count === 1 ? "oneUpdate" : "updates", {
            n: story.unread_count,
          })}
        </strong>
      )}
      <StateLabel value={story.latest_status} />
    </div>
  );
}
function StoryCard({
  story,
  art = false,
  onBookmarkChange,
}: {
  story: Summary;
  art?: boolean;
  onBookmarkChange?: () => void;
}) {
  const { t } = useReader();
  return (
    <article className="story-card" data-story-id={story.id}>
      {art && <EditorialArt topic={story.topic} />}
      <p className="eyebrow">
        <TopicName id={story.topic} />
        {story.synthetic && <> / {t("synthetic")}</>}
      </p>
      <h2>
        <a href={`/stories/${encodeURIComponent(story.id)}`}>{story.title}</a>
      </h2>
      <p>{story.summary}</p>
      <p className="meta">
        {t("updated")}{" "}
        <Timestamp
          value={story.updated_at}
          dateOnly={story.date_only}
          relative
        />
        {story.read_at && (
          <>
            {" "}
            · {t("readAt")} <Timestamp value={story.read_at} relative />
          </>
        )}
      </p>
      <StoryMeta story={story} />
      <Bookmark story={story} onChange={onBookmarkChange} />
    </article>
  );
}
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
  const offset = Math.max(0, Math.min(9996, Number(params.get("offset")) || 0));
  const [term, setTerm] = useState(q);
  const personal = ["following", "bookmarks", "history"].includes(view);
  const resource = useResource(
    () =>
      personal && !user
        ? Promise.resolve({ stories: [] })
        : api.feed({
            lang: locale,
            view,
            q,
            topic: selectedTopic,
            limit: 12,
            offset,
          }),
    [locale, user?.id, view, q, selectedTopic, offset],
  );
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
      <div className="edition-line">
        <span>{t("edition")}</span>
        <span>
          {new Intl.DateTimeFormat(locale, { dateStyle: "long" }).format(
            new Date(),
          )}
        </span>
      </div>
      {(view !== "home" || topic || search) && (
        <header className="page-heading">
          <p className="eyebrow">Tellurium / {t("reporting")}</p>
          <h1>{title}</h1>
        </header>
      )}
      {search && (
        <form className="search-form" action="/search" role="search">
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
      ) : !resource.data?.stories.length ? (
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
                    : view === "following"
                      ? "emptyFollowing"
                      : "emptyHome",
            )}
          </p>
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
                <article
                  className="lead"
                  data-story-id={resource.data.stories[0].id}
                >
                  <p className="eyebrow">
                    <TopicName id={resource.data.stories[0].topic} />
                    {resource.data.stories[0].synthetic && (
                      <> / {t("synthetic")}</>
                    )}
                  </p>
                  <h1>
                    <a
                      href={`/stories/${encodeURIComponent(resource.data.stories[0].id)}`}
                    >
                      {resource.data.stories[0].title}
                    </a>
                  </h1>
                  <p className="deck">{resource.data.stories[0].summary}</p>
                  <p className="byline">
                    {t("updated")}{" "}
                    <Timestamp
                      value={resource.data.stories[0].updated_at}
                      dateOnly={resource.data.stories[0].date_only}
                      relative
                    />
                  </p>
                  <StoryMeta story={resource.data.stories[0]} />
                  <EditorialArt topic={resource.data.stories[0].topic} />
                  <a
                    className="read-link"
                    href={`/stories/${encodeURIComponent(resource.data.stories[0].id)}`}
                  >
                    {t("readStory")} <span aria-hidden="true">↗</span>
                  </a>
                  <Bookmark story={resource.data.stories[0]} />
                </article>
                <aside className="latest">
                  <h2>{t("recent")}</h2>
                  {resource.data.stories.slice(1, 4).map((story) => (
                    <StoryCard key={story.id} story={story} />
                  ))}
                  {resource.data.stories.length === 1 && (
                    <p>
                      <a href="/sources">{t("sourceRegistry")} →</a>
                    </p>
                  )}
                </aside>
              </div>
              {resource.data.stories.length > 4 && (
                <section className="more-stories">
                  <h2>{t("moreStories")}</h2>
                  <div className="story-cards">
                    {resource.data.stories.slice(4).map((story) => (
                      <StoryCard key={story.id} story={story} art />
                    ))}
                  </div>
                </section>
              )}
            </>
          ) : (
            <div className="story-cards">
              {resource.data.stories.map((story) => (
                <StoryCard
                  key={story.id}
                  story={story}
                  art
                  onBookmarkChange={
                    view === "bookmarks" ? resource.retry : undefined
                  }
                />
              ))}
            </div>
          )}
          <nav
            className="pagination"
            aria-label={t("page", { n: offset / 12 + 1 })}
          >
            {offset > 0 && (
              <a className="button" href={pageLink(Math.max(0, offset - 12))}>
                {t("previous")}
              </a>
            )}
            <span>{t("page", { n: Math.floor(offset / 12) + 1 })}</span>
            {resource.data.stories.length === 12 && offset < 9996 && (
              <a className="button" href={pageLink(offset + 12)}>
                {t("next")}
              </a>
            )}
          </nav>
        </>
      )}
    </>
  );
}
