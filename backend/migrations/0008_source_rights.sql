ALTER TABLE sources ADD COLUMN next_review_at DATE;
-- Give existing explicitly dated approvals a bounded review window.
UPDATE sources SET next_review_at = reviewed_at + 365
WHERE review_status = 'approved' AND reviewed_at IS NOT NULL AND license_url IS NOT NULL;

CREATE TABLE source_rights_decisions (
    id TEXT PRIMARY KEY,
    source_id TEXT NOT NULL REFERENCES sources(id),
    action TEXT NOT NULL CHECK (action IN ('pause', 'withdraw-ai', 'withdraw-display', 'revoke-storage')),
    reviewer TEXT NOT NULL,
    operator TEXT NOT NULL DEFAULT session_user,
    policy_version TEXT NOT NULL,
    scope TEXT NOT NULL,
    terms_url TEXT NOT NULL,
    decided_at DATE NOT NULL,
    next_review_at DATE NOT NULL CHECK (next_review_at > decided_at),
    applied_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    stories_purged BIGINT NOT NULL DEFAULT 0
);

-- A minimal suppression record survives deletion. Other publishers cannot
-- recreate the same retired story with a new revision or a restored cursor.
CREATE TABLE retired_stories (
    story_id TEXT PRIMARY KEY,
    decision_id TEXT NOT NULL REFERENCES source_rights_decisions(id)
);

CREATE VIEW source_permissions AS
SELECT src.id,
       approved AND src.allow_storage AS storage,
       approved AND src.allow_storage AND src.allow_display AS display,
       approved AND src.allow_storage AND src.allow_display AND src.allow_ai AS ai
FROM sources src
CROSS JOIN LATERAL (
    SELECT COALESCE(src.review_status = 'approved' AND src.terms_url <> ''
        AND src.license_url <> '' AND src.reviewed_at <= today
        AND src.next_review_at > today, false)
        AND current_setting('tellurium.rights_quarantine', true) IS DISTINCT FROM 'on' AS approved
    FROM (SELECT (clock_timestamp() AT TIME ZONE 'UTC')::date AS today) calendar
) policy;

CREATE OR REPLACE VIEW visible_stories AS
SELECT s.*, NOT EXISTS (
    SELECT 1 FROM evidence e LEFT JOIN source_permissions p ON p.id = e.source_id
    WHERE e.story_id = s.id AND p.ai IS DISTINCT FROM true
) AS ai_allowed
FROM stories s
WHERE NOT EXISTS (SELECT 1 FROM retired_stories r WHERE r.story_id = s.id)
  AND EXISTS (SELECT 1 FROM evidence e WHERE e.story_id = s.id)
  AND NOT EXISTS (
    SELECT 1 FROM evidence e LEFT JOIN source_permissions p ON p.id = e.source_id
    WHERE e.story_id = s.id AND p.display IS DISTINCT FROM true
);
