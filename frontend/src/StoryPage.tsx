import { useEffect } from "react";
import { api, type Story } from "./api";
import { useReader } from "./ReaderContext";
import { useResource } from "./useResource";
import { Timestamp } from "./Timestamp";
import { EditorialArt } from "./EditorialArt";
import { ReadNotice, Citation, Timeline, ValueChange } from "./StoryReporting";
import { ArticleBody } from "./ArticleBody";
import {
  Bookmark,
  StoryNumber,
  TopicName,
  StateLabel,
  Loading,
  Failure,
} from "./UI";
export function StoryContent({ story }: { story: Story }) {
  const { t } = useReader();
  useEffect(() => {
    const section = document.title;
    document.title = `${story.title} · Tellurium`;
    return () => {
      document.title = section;
    };
  }, [story.title]);
  const unread = story.timeline.filter(
    (item) =>
      story.read_revision !== null && item.revision > story.read_revision,
  );
  return (
    <>
      <a className="back-link" href="/">
        ← {t("back")}
      </a>
      <article>
        <header className="story-header">
          <p className="eyebrow">
            <StoryNumber story={story} />
            <TopicName id={story.topic} />
            {story.synthetic && <> / {t("synthetic")}</>}
            {!story.synthetic && <> / {t("official")}</>}
          </p>
          <h1 id={`title-${story.id}`}>{story.title}</h1>
          <p className="deck">{story.summary}</p>
          <div className="story-toolbar">
            <div className="story-details">
              <p className="byline">
                {t("updated")}{" "}
                <Timestamp
                  value={story.updated_at}
                  dateOnly={story.date_only}
                />{" "}
                ·{" "}
                {t(story.source_count === 1 ? "oneSource" : "sourceCount", {
                  n: story.source_count,
                })}
              </p>
              {story.event_at && (
                <p className="meta">
                  {t("event")}{" "}
                  <Timestamp
                    value={story.event_at}
                    dateOnly={story.date_only}
                  />
                </p>
              )}
              <StateLabel value={story.latest_status} />
            </div>
            <Bookmark story={story} />
          </div>
        </header>
        <div className="story-grid">
          <div className="story-body">
            {unread.length === 0 ? (
              <ReadNotice story={story} quiet />
            ) : (
              <section className="changes">
                <p className="eyebrow">{t("since")}</p>
                <h2>{t("changes")}</h2>
                <p>{t("retained")}</p>
                {unread.map((item) => (
                  <div key={item.revision}>
                    <h3>{item.title}</h3>
                    <ValueChange
                      previous={
                        item.time_only
                          ? item.previous_value
                          : (item.previous_value ?? t("notEstablished"))
                      }
                      value={item.new_value}
                      timeOnly={item.time_only}
                    />
                    <Citation id={item.evidence_id} />
                  </div>
                ))}
                <ReadNotice story={story} />
              </section>
            )}
            {story.synthetic && (
              <EditorialArt id={story.id} topic={story.topic} />
            )}
            {story.article && (
              <ArticleBody story={story} article={story.article} />
            )}
            <section className="background">
              <h2>{t("contextTitle")}</h2>
              <p>{story.context}</p>
              {!!story.article?.unknowns.length && (
                <>
                  <h3>{t("unknowns")}</h3>
                  <ul>
                    {story.article.unknowns.map((item) => (
                      <li key={item}>{item}</li>
                    ))}
                  </ul>
                </>
              )}
            </section>
            <Timeline story={story} />
          </div>
          <aside className="story-aside">
            <h2>{t("sourceFile")}</h2>
            <p>{t("sourceIntro")}</p>
            {story.sources.length === 0 && <p>{t("noSources")}</p>}
            {story.sources.map((source) => (
              <div key={source.id} className="source-item">
                <span className="meta">
                  {t("published")}{" "}
                  <Timestamp
                    value={source.published_at}
                    dateOnly={source.date_only}
                  />
                </span>
                <Citation id={source.id} label={source.publisher} />
              </div>
            ))}
            <p className="meta">{t("factualNote")}</p>
          </aside>
        </div>
      </article>
    </>
  );
}
export function StoryPage({ id }: { id: string }) {
  const { locale, user } = useReader();
  const resource = useResource(
    () => api.story(id, locale),
    [id, locale, user?.id],
  );
  return resource.loading ? (
    <Loading />
  ) : resource.error ? (
    <Failure retry={resource.retry} />
  ) : resource.data ? (
    <StoryContent key={`${id}:${locale}:${user?.id}`} story={resource.data} />
  ) : null;
}
