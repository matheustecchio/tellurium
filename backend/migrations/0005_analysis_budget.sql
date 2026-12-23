-- One small row per reader, shared across processes. No story text, prompt or
-- interest data enters this table. A reservation is consumed even on a timeout.
CREATE TABLE analysis_budgets (
    reader_id TEXT PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE,
    window_started_at TIMESTAMPTZ NOT NULL,
    last_attempt_at TIMESTAMPTZ NOT NULL,
    attempts SMALLINT NOT NULL CHECK (attempts BETWEEN 1 AND 5)
);
