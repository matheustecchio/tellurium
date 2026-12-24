import { useState } from "react";
import { api, type Story, type Analysis } from "./api";
import { Citation } from "./StoryReporting";
export function AnalysisPanel({ story }: { story: Story }) {
  const [context, setContext] = useState("");
  const [consent, setConsent] = useState(false);
  const [result, setResult] = useState<Analysis>();
  const [pending, setPending] = useState(false);
  const [error, setError] = useState(false);
  function edit(value: string) {
    setContext(value);
    setConsent(false);
    setResult(undefined);
  }
  async function analyze() {
    if (!consent || pending || !story.ai_allowed) return;
    const approvedContext = context.trim();
    setPending(true);
    setConsent(false);
    setContext("");
    setError(false);
    setResult(undefined);
    try {
      setResult(
        await api.analyze(story.id, {
          context: approvedContext,
          consent: true,
          revision: story.revision,
          provider: "deterministic",
          model: "local-v1",
        }),
      );
    } catch {
      setError(true);
    } finally {
      setPending(false);
    }
  }
  if (!story.ai_allowed) return null;
  return (
    <section className="analysis" aria-labelledby="analysis-title">
      <p className="eyebrow">A different lens</p>
      <h2 id="analysis-title">What could this mean for you?</h2>
      <p>
        Optional interpretation, separate from the reporting. Your context
        changes the analysis, never the facts.
      </p>
      <label htmlFor="context">
        Your context{" "}
        <span className="meta">(optional, up to 2,000 characters)</span>
      </label>
      <textarea
        id="context"
        value={context}
        maxLength={2000}
        rows={3}
        disabled={pending}
        onChange={(event) => edit(event.target.value)}
        placeholder="Only include what you want considered."
      />
      <div className="samples">
        <span>Try a sample:</span>
        <button
          disabled={pending}
          onClick={() =>
            edit("I commute on Route 24 and need to arrive by 09:00.")
          }
        >
          Commuter
        </button>
        <button
          disabled={pending}
          onClick={() => edit("I cycle to work instead of taking Route 24.")}
        >
          Cyclist
        </button>
        <button disabled={pending} onClick={() => edit("")}>
          Clear
        </button>
      </div>
      <p className="meta">
        Only the local deterministic provider (local-v1) receives this draft.
        Each request clears the draft and requires a new opt-in. Avoid sensitive
        information.
      </p>
      <label className="consent">
        <input
          type="checkbox"
          checked={consent}
          disabled={pending}
          onChange={(event) => setConsent(event.target.checked)}
        />
        I agree to send this story and any context above for this analysis.
      </label>
      <button
        className="primary"
        disabled={!consent || pending}
        onClick={() => void analyze()}
      >
        {pending ? "Preparing interpretation…" : "Request analysis ↗"}
      </button>
      {error && (
        <p role="alert">
          Analysis is unavailable. You can try requesting it again.
        </p>
      )}
      {result && (
        <div className="analysis-result" role="status">
          <p className="eyebrow">
            Generated interpretation · {result.provider} / {result.model}
          </p>
          <p>
            <strong>Reported</strong> · {result.reporting}
          </p>
          <p>
            <strong>Possible relevance</strong> · {result.text}
          </p>
          {result.question && (
            <p>
              <strong>Question to check</strong> · {result.question}
            </p>
          )}
          <p className="meta">
            {result.used_context
              ? "Uses the context you supplied."
              : "No personal context used."}{" "}
            Arrival time is not established by the departure time.
          </p>
          {result.evidence_ids.map((id) => (
            <Citation key={id} id={id} label="Analysis evidence" />
          ))}
        </div>
      )}
    </section>
  );
}
