-- Reader identity is server-issued. No client chooses a cursor owner.
CREATE TABLE accounts (
    id TEXT PRIMARY KEY,
    email TEXT UNIQUE NOT NULL CHECK (email = lower(email) AND length(email) BETWEEN 3 AND 254),
    password_hash TEXT,
    display_name TEXT NOT NULL CHECK (length(display_name) BETWEEN 1 AND 80),
    locale TEXT NOT NULL DEFAULT 'en' CHECK (locale IN ('en', 'pt-BR')),
    theme TEXT NOT NULL DEFAULT 'system' CHECK (theme IN ('system', 'light', 'dark')),
    is_admin BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((id = 'demo') = (password_hash IS NULL))
);

-- Preserve the first milestone's CLI-only read cursor. This row cannot sign in.
INSERT INTO accounts (id, email, display_name) VALUES ('demo', 'demo@fixture.invalid', 'Fixture reader');
ALTER TABLE reads ADD FOREIGN KEY (reader_id) REFERENCES accounts(id) ON DELETE CASCADE;
CREATE INDEX reads_by_reader ON reads (reader_id, read_at DESC);

CREATE TABLE sessions (
    token_hash BYTEA PRIMARY KEY CHECK (octet_length(token_hash) = 32),
    reader_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE CHECK (reader_id <> 'demo'),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL CHECK (expires_at > created_at)
);
CREATE INDEX session_expiry ON sessions (expires_at);
CREATE INDEX sessions_by_reader ON sessions (reader_id);

CREATE TABLE topics (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    name_pt TEXT NOT NULL
);
INSERT INTO topics VALUES
    ('transport', 'Transport', 'Transporte'),
    ('climate', 'Climate', 'Clima'),
    ('science', 'Science', 'Ciência'),
    ('economy', 'Economy', 'Economia'),
    ('culture', 'Culture', 'Cultura'),
    ('technology', 'Technology', 'Tecnologia');

ALTER TABLE stories ADD FOREIGN KEY (topic) REFERENCES topics(id);
CREATE TABLE follows (
    reader_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    topic TEXT NOT NULL REFERENCES topics(id) ON DELETE CASCADE,
    PRIMARY KEY (reader_id, topic)
);
CREATE TABLE bookmarks (
    reader_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (reader_id, story_id)
);
CREATE INDEX bookmarks_by_reader ON bookmarks (reader_id, created_at DESC);
