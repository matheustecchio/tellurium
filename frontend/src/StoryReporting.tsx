import { useEffect, useState } from "react";
import { api, type Story, type Evidence } from "./api";
import { Timestamp } from "./Timestamp";
export function ReadNotice({ story }: { story: Story }) {
  const [state, setState] = useState("Saving this reading…");
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let active = true;
    api
      .session()
      .then(async ({ user }) => {
        if (!active) return;
        if (!user) {
          setState(
            "Guest reading. Reading history is available to signed-in readers.",
          );
          return;
        }
        await api.read(story.id, story.revision);
        if (active)
          setState(
            "Reading saved. This view keeps the changes you arrived with.",
          );
      })
      .catch(() => {
        if (active) setState("Reading could not be saved.");
      });
    return () => {
      active = false;
    };
  }, [story.id, story.revision, attempt]);
  return (
    <p className="read-status" role="status">
      {state}{" "}
      {state === "Reading could not be saved." && (
        <button onClick={() => setAttempt(attempt + 1)}>Retry saving</button>
      )}
    </p>
  );
}

export function Citation({ id, label }: { id: string; label?: string }) {
  const [open, setOpen] = useState(false);
  const [source, setSource] = useState<Evidence>();
  const [error, setError] = useState(false);
  async function load() {
    setError(false);
    setOpen(true);
    try {
      setSource(await api.evidence(id));
    } catch {
      setError(true);
    }
  }
  return (
    <div className="citation">
      <button
        className="text-button"
        aria-expanded={open}
        onClick={() => (open ? setOpen(false) : void load())}
      >
        {label ?? "View source"} {open ? "−" : "↗"}
      </button>
      {open && (
        <div className="source-detail">
          {error ? (
            <p role="alert">
              Source unavailable.{" "}
              <button onClick={() => void load()}>Try again</button>
            </p>
          ) : source ? (
            <>
              <h3>{source.publisher}</h3>
              <p>{source.title}</p>
              {source.observation && <p>{source.observation}</p>}
              <p>{source.attribution}</p>
              <small>
                Published{" "}
                <Timestamp
                  value={source.published_at}
                  dateOnly={source.date_only}
                />
              </small>
              <p className="meta">Local evidence record · {source.id}</p>
            </>
          ) : (
            <p role="status">Loading source…</p>
          )}
        </div>
      )}
    </div>
  );
}

export function Timeline({ story }: { story: Story }) {
  return (
    <section aria-labelledby="timeline-title">
      <div className="section-heading">
        <h2 id="timeline-title">The story so far</h2>
        <span>Latest first</span>
      </div>
      {story.timeline.length === 0 && (
        <p>No developments have been recorded yet.</p>
      )}
      <ol className="timeline">
        {story.timeline.map((item) => (
          <li key={item.revision}>
            <div className="meta">
              <Timestamp value={item.occurred_at} /> · {item.status}
            </div>
            <h3>{item.title}</h3>
            <p>{item.detail}</p>
            <p className="value-change">
              {item.previous_value !== null && (
                <>
                  <span className="old-value">{item.previous_value}</span>
                  <span aria-label="changed to"> → </span>
                </>
              )}
              <strong>{item.new_value}</strong>
            </p>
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
