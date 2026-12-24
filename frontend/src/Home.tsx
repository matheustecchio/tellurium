import type { Summary } from "./api";
import { copy } from "./i18n";
import { Timestamp } from "./Timestamp";
import { Satellite, RouteIllustration } from "./Illustrations";
export function Home({ stories }: { stories: Summary[] }) {
  const lead = stories.find((s) => s.id === "route-24");
  return (
    <>
      <div className="edition-line">
        <span>THE DEVELOPING EDITION</span>
        <span>Fictional timetable scenario</span>
      </div>
      {!lead ? (
        <div className="notice" role="status">
          <h1>No reporting available yet.</h1>
          <p>{copy.empty}</p>
        </div>
      ) : (
        <div className="front-grid">
          <article className="lead">
            <p className="eyebrow">Transport / The timetable story</p>
            <h1>
              <a href="/stories/route-24">{lead.title}</a>
            </h1>
            <p className="deck">{lead.summary}</p>
            <p className="byline">
              Updated <Timestamp value={lead.updated_at} />
            </p>
            <div className="art-link">
              <RouteIllustration />
            </div>
            <div className="art-caption">
              <span>Route 24 · An illustrated journey</span>
              <span>Fictional reporting</span>
            </div>
            <a className="read-link" href="/stories/route-24">
              Follow the story <span>↗</span>
            </a>
          </article>
          <aside className="latest">
            <p className="eyebrow">On the record</p>
            <h2>Recent developments</h2>
            <div className="latest-item">
              <span className="meta">LATEST DEVELOPMENT</span>
              <h3>
                <a href="/stories/route-24">{lead.title}</a>
              </h3>
              <p>
                {lead.unread_count > 0
                  ? `${lead.unread_count} unread development${lead.unread_count === 1 ? "" : "s"} since your last reading.`
                  : lead.read_revision === null
                    ? "Your first visit sets the baseline."
                    : "You’re up to date."}
              </p>
              <span className="meta">
                {lead.source_count}{" "}
                {lead.source_count === 1 ? "source" : "sources"} · Revision{" "}
                {lead.revision}
              </span>
            </div>
            <div className="editor-note">
              <Satellite />
              <h3>Beyond the headlines.</h3>
              <p>
                Reported facts first.
                <br />
                Context alongside.
                <br />
                Interpretation, on your terms.
              </p>
            </div>
          </aside>
        </div>
      )}
    </>
  );
}
