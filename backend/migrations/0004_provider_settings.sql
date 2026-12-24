-- One profile per account. Authenticated envelopes include a fresh nonce.
-- The encryption key and destination policy live outside PostgreSQL.
CREATE TABLE provider_settings (
    reader_id TEXT PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK (provider IN ('deterministic', 'openai-compatible')),
    model TEXT NOT NULL CHECK (length(model) BETWEEN 1 AND 120),
    key_ciphertext BYTEA,
    context_ciphertext BYTEA,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (provider <> 'openai-compatible' OR key_ciphertext IS NOT NULL),
    CHECK (key_ciphertext IS NULL OR octet_length(key_ciphertext) > 28),
    CHECK (context_ciphertext IS NULL OR octet_length(context_ciphertext) > 28)
);
