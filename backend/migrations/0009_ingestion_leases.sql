ALTER TABLE sources ADD COLUMN ingestion_epoch BIGINT NOT NULL DEFAULT 0;

CREATE FUNCTION advance_ingestion_epoch() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF ROW(NEW.enabled, NEW.kind, NEW.terms_url, NEW.license_url, NEW.review_status,
           NEW.reviewed_at, NEW.next_review_at, NEW.allow_storage, NEW.allow_display, NEW.allow_ai)
       IS DISTINCT FROM
       ROW(OLD.enabled, OLD.kind, OLD.terms_url, OLD.license_url, OLD.review_status,
           OLD.reviewed_at, OLD.next_review_at, OLD.allow_storage, OLD.allow_display, OLD.allow_ai)
    THEN
        NEW.ingestion_epoch := OLD.ingestion_epoch + 1;
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER source_ingestion_policy_epoch BEFORE UPDATE ON sources
FOR EACH ROW EXECUTE FUNCTION advance_ingestion_epoch();

ALTER TABLE ingestion_runs DROP CONSTRAINT ingestion_runs_status_check;
ALTER TABLE ingestion_runs ADD CONSTRAINT ingestion_runs_status_check
    CHECK (status IN ('running', 'success', 'failure', 'skipped', 'interrupted'));
ALTER TABLE ingestion_runs ADD COLUMN lease_expires_at TIMESTAMPTZ;

-- A pre-lease running row has no recoverable worker owner.
UPDATE ingestion_runs SET status='interrupted', finished_at=clock_timestamp(),
    error_code='interrupted' WHERE status='running';
ALTER TABLE ingestion_runs ADD CONSTRAINT ingestion_runs_running_has_lease
    CHECK (status <> 'running' OR (lease_expires_at IS NOT NULL AND finished_at IS NULL));
CREATE UNIQUE INDEX one_active_ingestion_claim ON ingestion_runs(source_id) WHERE status='running';
