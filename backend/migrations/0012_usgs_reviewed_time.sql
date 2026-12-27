-- Earlier workers used "corrected" for every reviewed USGS observation.
-- A correction requires a prior established clock and a committed revision.
WITH reviewed_revisions AS (
    SELECT e.id, e.reported_event_at,
           lag(e.reported_event_at) OVER (PARTITION BY e.story_id ORDER BY d.revision) AS prior_time
    FROM evidence e
    JOIN developments d ON d.story_id = e.story_id AND d.evidence_id = e.id
    WHERE e.source_id = 'usgs' AND e.event_timing IN ('observed', 'corrected')
)
UPDATE evidence e
SET event_timing = 'observed'
WHERE e.source_id = 'usgs' AND e.event_timing = 'corrected'
  AND NOT EXISTS (
    SELECT 1
    FROM reviewed_revisions r
    WHERE r.id = e.id AND r.prior_time IS NOT NULL AND r.prior_time <> r.reported_event_at
  );
