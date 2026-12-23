-- The facts and the reader cursor have separate lifetimes.
CREATE TABLE stories (
    id TEXT PRIMARY KEY,
    topic TEXT NOT NULL,
    title TEXT NOT NULL,
    summary TEXT NOT NULL,
    context TEXT NOT NULL,
    event_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL,
    revision INTEGER NOT NULL CHECK (revision >= 1),
    current_value TEXT NOT NULL
);

CREATE INDEX stories_order ON stories (updated_at DESC, id);

CREATE TABLE evidence (
    id TEXT PRIMARY KEY,
    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    source_id TEXT NOT NULL,
    publisher TEXT NOT NULL,
    title TEXT NOT NULL,
    url TEXT NOT NULL,
    published_at TIMESTAMPTZ NOT NULL,
    attribution TEXT NOT NULL,
    UNIQUE (story_id, id)
);

CREATE INDEX evidence_by_story ON evidence (story_id, published_at);

CREATE TABLE developments (
    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK (revision >= 1),
    title TEXT NOT NULL,
    detail TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('confirmed', 'disputed', 'unknown')),
    previous_value TEXT,
    new_value TEXT NOT NULL,
    evidence_id TEXT NOT NULL,
    occurred_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (story_id, revision),
    FOREIGN KEY (story_id, evidence_id) REFERENCES evidence(story_id, id)
);

CREATE TABLE reads (
    reader_id TEXT NOT NULL,
    story_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    read_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (reader_id, story_id),
    FOREIGN KEY (story_id, revision) REFERENCES developments(story_id, revision) ON DELETE CASCADE
);
