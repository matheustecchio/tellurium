import type { Story } from "./api";
import { Timestamp } from "./Timestamp";
import { RouteIllustration } from "./Illustrations";
import { ReadNotice, Citation, Timeline } from "./StoryReporting";
import { AnalysisPanel } from "./AnalysisPanel";
export function StoryPage({ story }: { story: Story }) {
  const unread = story.timeline.filter(
    (item) =>
      story.read_revision !== null && item.revision > story.read_revision,
  );
  return (
    <>
      <a className="back-link" href="/">
        ← The front page
      </a>
      <article>
        <header className="story-header">
          <p className="eyebrow">{story.topic} / A developing story</p>
          <h1>{story.title}</h1>
          <p className="deck">{story.summary}</p>
          <p className="byline">
            Updated <Timestamp value={story.updated_at} /> ·{" "}
            {story.source_count}{" "}
            {story.source_count === 1 ? "source" : "sources"}
          </p>
          <p className="meta">
            Fictional timetable scenario
            {story.event_at && (
              <>
                {" "}
                · Event <Timestamp value={story.event_at} />
              </>
            )}
          </p>
        </header>
        <div className="story-grid">
          <div className="story-body">
            <section className="changes">
              <p className="eyebrow">Since your last reading</p>
              <h2>
                {story.read_revision === null
                  ? "A fresh perspective."
                  : unread.length
                    ? "Here’s what changed."
                    : "You’re up to date."}
              </h2>
              <p>
                {story.read_revision === null
                  ? "This first visit is your baseline. The full timeline is below."
                  : unread.length
                    ? "These changes stay visible for this visit, even after your reading is saved."
                    : "No new material developments since your last reading."}
              </p>
              {unread.map((item) => (
                <div key={item.revision}>
                  <h3>{item.title}</h3>
                  <p className="value-change">
                    {item.previous_value ?? "Not previously established"} →{" "}
                    <strong>{item.new_value}</strong>
                  </p>
                  <Citation id={item.evidence_id} />
                </div>
              ))}
              <ReadNotice story={story} />
            </section>
            <RouteIllustration />
            <Timeline story={story} />
            <section className="background">
              <p className="eyebrow">The bigger picture</p>
              <h2>The context</h2>
              <p>{story.context}</p>
            </section>
            <AnalysisPanel story={story} />
          </div>
          <aside className="story-aside">
            <h2>The source file</h2>
            <p>
              Every development has a trail. Inspect the local records behind
              this story.
            </p>
            {story.sources.length === 0 && <p>No source records available.</p>}
            {story.sources.map((source) => (
              <div key={source.id} className="source-item">
                <span className="meta">
                  Published <Timestamp value={source.published_at} />
                </span>
                <Citation id={source.id} label={source.publisher} />
              </div>
            ))}
            <p className="meta">
              Evidence is fictional and provided locally. Publication time and
              event time are distinct.
            </p>
          </aside>
        </div>
      </article>
    </>
  );
}
