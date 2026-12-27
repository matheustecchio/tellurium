ALTER TABLE accounts ADD COLUMN contact_verified_at TIMESTAMPTZ;

-- One pending challenge per address and purpose. Store only a domain-bound
-- digest of the random code. Recovery is scoped to the existing account.
CREATE TABLE account_challenges (
    purpose TEXT NOT NULL CHECK (purpose IN ('verify', 'recover')),
    email TEXT NOT NULL,
    reader_id TEXT REFERENCES accounts(id) ON DELETE CASCADE,
    digest BYTEA NOT NULL CHECK (octet_length(digest)=32),
    expires_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (purpose,email),
    CHECK ((purpose='verify') = (reader_id IS NULL))
);
CREATE INDEX account_challenge_expiry ON account_challenges(expires_at);

-- Short-lived hashed bucket identities coordinate controls across replicas.
CREATE TABLE account_attempt_limits (
    scope TEXT NOT NULL,
    fingerprint BYTEA NOT NULL,
    attempts INTEGER NOT NULL CHECK (attempts BETWEEN 1 AND 60),
    expires_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (scope,fingerprint)
);
