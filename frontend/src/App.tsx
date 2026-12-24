import { useEffect, useState } from "react";
import { api, type Story, type Summary } from "./api";
import { copy } from "./i18n";
import { Satellite } from "./Illustrations";
import { Home } from "./Home";
import { StoryPage } from "./StoryPage";
function Failure({ retry }: { retry: () => void }) {
  return (
    <div className="notice" role="alert">
      <h1>Reporting is temporarily unavailable</h1>
      <p>{copy.error}</p>
      <button onClick={retry}>{copy.retry}</button>
    </div>
  );
}

export default function App() {
  const [data, setData] = useState<{ stories: Summary[] } | Story>();
  const [error, setError] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const path = window.location.pathname;
  const isStory = path === "/stories/route-24";
  const knownPath = path === "/" || isStory;
  useEffect(() => {
    let active = true;
    if (knownPath)
      (isStory ? api.story("route-24") : api.feed())
        .then((value) => {
          if (active) setData(value);
        })
        .catch(() => {
          if (active) setError(true);
        });
    return () => {
      active = false;
    };
  }, [isStory, knownPath, attempt]);
  return (
    <>
      <a className="skip-link" href="#main">
        Skip to content
      </a>
      <div className="page">
        <header className="masthead">
          <a className="brand" href="/">
            <Satellite />
            <span>
              Tellurium<small>{copy.tagline}</small>
            </span>
          </a>
          <span className="masthead-note">
            The developing edition
            <br />
            Transport
          </span>
        </header>
        <nav className="navigation" aria-label="Main">
          <a href="/" aria-current={!isStory ? "page" : undefined}>
            The front page
          </a>
          <a
            href="/stories/route-24"
            aria-current={isStory ? "page" : undefined}
          >
            The timetable story
          </a>
        </nav>
        <main id="main" tabIndex={-1}>
          {!knownPath ? (
            <div className="notice">
              <h1>Page not found</h1>
              <a href="/">Return to the front page</a>
            </div>
          ) : error ? (
            <Failure
              retry={() => {
                setError(false);
                setAttempt(attempt + 1);
              }}
            />
          ) : !data ? (
            <div className="loading" role="status">
              <p>{copy.loading}</p>
              <div />
              <div />
            </div>
          ) : "stories" in data ? (
            <Home stories={data.stories} />
          ) : (
            <StoryPage story={data} />
          )}
        </main>
        <footer>
          <strong>
            Tellurium<span> / </span>
          </strong>
          <span>{copy.tagline}</span>
          <p>Fictional timetable scenario</p>
        </footer>
      </div>
    </>
  );
}
