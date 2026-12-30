INSERT INTO topics (id, name, name_pt)
VALUES ('public-affairs', 'Public affairs', 'Assuntos públicos');

ALTER TABLE sources ADD COLUMN model_local_only BOOLEAN NOT NULL DEFAULT false;

-- These grants cover only the structured fields described in docs/sources.md.
-- Leave reviewed article and debate-record grants separate from API grants.
INSERT INTO sources (id, name, kind, terms_url, license_url, attribution, review_status,
                     reviewed_at, next_review_at, allow_storage, allow_display, allow_ai, enabled)
VALUES
    ('cso-unemployment', 'CSO Ireland · Monthly unemployment', 'official',
     'https://www.cso.ie/en/aboutus/whoweare/copyrightpolicy/',
     'https://creativecommons.org/licenses/by/4.0/',
     'Central Statistics Office Ireland · MUM01', 'approved', DATE '2026-12-28', DATE '2027-03-28',
     true, true, true, false),
    ('eurostat-unemployment', 'Eurostat · EU monthly unemployment', 'official',
     'https://ec.europa.eu/eurostat/help/copyright-notice',
     'https://creativecommons.org/licenses/by/4.0/',
     'European Commission, Eurostat · une_rt_m', 'approved', DATE '2026-12-28', DATE '2027-03-28',
     true, true, true, false),
    ('oireachtas-acts', 'Oireachtas · Enacted legislation', 'official',
     'https://api.oireachtas.ie/',
     'https://creativecommons.org/licenses/by/4.0/',
     'Houses of the Oireachtas Service · Legislation API', 'approved', DATE '2026-12-28', DATE '2027-03-28',
     true, true, false, false);

UPDATE sources SET model_local_only=true WHERE id IN ('cso-unemployment', 'eurostat-unemployment');

CREATE VIEW story_model_access AS
SELECT s.id, s.revision, s.ai_allowed,
       s.ai_allowed AND NOT EXISTS (
           SELECT 1 FROM evidence e JOIN sources src ON src.id=e.source_id
           WHERE e.story_id=s.id AND src.model_local_only
       ) AS hosted_ai_allowed
FROM visible_stories s;
