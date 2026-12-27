ALTER TABLE evidence
    ADD COLUMN reported_event_at TIMESTAMPTZ,
    ADD COLUMN event_timing TEXT NOT NULL DEFAULT 'unrecorded',
    ADD CONSTRAINT reported_event_time_has_precision CHECK (
        (event_timing IN ('undated', 'unrecorded') AND reported_event_at IS NULL)
        OR
        (event_timing IN ('scheduled', 'observed', 'estimated', 'date-only', 'corrected')
            AND reported_event_at IS NOT NULL)
    );

ALTER TABLE developments ADD COLUMN time_only BOOLEAN NOT NULL DEFAULT FALSE;
