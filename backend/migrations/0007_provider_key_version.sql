-- Both fields are sealed together on every save. Existing envelopes use version 1.
ALTER TABLE provider_settings ADD COLUMN key_version INTEGER NOT NULL DEFAULT 1
    CHECK (key_version > 0);
