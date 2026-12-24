-- Policy is reviewed in code. The only administrator-editable field is enabled.
CREATE TABLE sources (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('fixture', 'official', 'discovery')),
    terms_url TEXT NOT NULL,
    license_url TEXT,
    attribution TEXT NOT NULL,
    review_status TEXT NOT NULL DEFAULT 'pending' CHECK (review_status IN ('pending', 'approved', 'rejected')),
    reviewed_at DATE,
    allow_storage BOOLEAN NOT NULL DEFAULT false,
    allow_display BOOLEAN NOT NULL DEFAULT false,
    allow_ai BOOLEAN NOT NULL DEFAULT false,
    enabled BOOLEAN NOT NULL DEFAULT false,
    last_attempt_at TIMESTAMPTZ,
    last_success_at TIMESTAMPTZ,
    last_error TEXT CHECK (length(last_error) <= 180),
    failure_count INTEGER NOT NULL DEFAULT 0 CHECK (failure_count >= 0),
    next_attempt_at TIMESTAMPTZ,
    items_processed INTEGER NOT NULL DEFAULT 0 CHECK (items_processed >= 0),
    CHECK (review_status <> 'approved' OR (reviewed_at IS NOT NULL AND license_url IS NOT NULL)),
    CHECK (review_status = 'approved' OR NOT (allow_storage OR allow_display OR allow_ai OR enabled)),
    CHECK (NOT enabled OR (allow_storage AND allow_display))
);

INSERT INTO sources (id, name, kind, terms_url, license_url, attribution, review_status,
                     reviewed_at, allow_storage, allow_display, allow_ai, enabled)
SELECT id, name, 'fixture', license, license, 'Tellurium · Original fictional bulletin (MIT)',
       'approved', DATE '2026-12-23', true, true, true, true
FROM (VALUES ('harbour-transit', 'Harbour Transit'), ('northbank-bulletin', 'Northbank Bulletin'),
             ('civic-desk', 'Northbank Civic Desk')) AS fixture(id, name)
CROSS JOIN (SELECT 'https://github.com/matheustecchio/tellurium/blob/main/LICENSE' AS license) AS rights;

INSERT INTO sources (id, name, kind, terms_url, license_url, attribution, review_status,
                     reviewed_at, allow_storage, allow_display, allow_ai, enabled)
VALUES
    ('usgs', 'U.S. Geological Survey', 'official',
     'https://earthquake.usgs.gov/earthquakes/feed/v1.0/geojson.php',
     'https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits',
     'U.S. Geological Survey · USGS-origin earthquake measurements only. Preliminary data may change.',
     'approved', DATE '2026-12-23', true, true, false, false),
    ('ecb', 'European Central Bank', 'official',
     'https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html',
     'https://www.ecb.europa.eu/services/disclaimer/html/index.en.html',
     'European Central Bank · Unmodified reference rates available free of charge at ecb.europa.eu. For information only.',
     'approved', DATE '2026-12-23', true, true, false, false),
    ('gdelt', 'GDELT', 'discovery',
     'https://www.gdeltproject.org/data.html', NULL,
     'Discovery review only. No rights to publisher content inferred.',
     'pending', DATE '2026-12-23', false, false, false, false);

ALTER TABLE evidence ADD FOREIGN KEY (source_id) REFERENCES sources(id);
CREATE INDEX evidence_by_source ON evidence (source_id, published_at DESC);

CREATE TABLE ingestion_runs (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    source_id TEXT NOT NULL REFERENCES sources(id),
    started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    finished_at TIMESTAMPTZ,
    status TEXT NOT NULL CHECK (status IN ('running', 'success', 'failure', 'skipped')),
    items_processed INTEGER NOT NULL DEFAULT 0 CHECK (items_processed >= 0),
    error_code TEXT CHECK (length(error_code) <= 80)
);
CREATE INDEX runs_by_source ON ingestion_runs (source_id, started_at DESC);

-- Localized synthesis is separate from original source names and links.
ALTER TABLE stories
    ADD COLUMN title_pt TEXT,
    ADD COLUMN summary_pt TEXT,
    ADD COLUMN context_pt TEXT,
    ADD COLUMN synthetic BOOLEAN NOT NULL DEFAULT true;
ALTER TABLE evidence ADD COLUMN title_pt TEXT;
ALTER TABLE developments
    ADD COLUMN title_pt TEXT,
    ADD COLUMN detail_pt TEXT,
    ADD COLUMN previous_value_pt TEXT,
    ADD COLUMN new_value_pt TEXT;

-- Pausing new fetches preserves the archive. Withdrawing display permission
-- hides the entire event, including any summary based on the withdrawn source.
CREATE VIEW visible_stories AS
SELECT s.*, NOT EXISTS (
    SELECT 1 FROM evidence e JOIN sources src ON src.id = e.source_id
    WHERE e.story_id = s.id AND NOT src.allow_ai
) AS ai_allowed
FROM stories s
WHERE EXISTS (SELECT 1 FROM evidence e WHERE e.story_id = s.id)
  AND NOT EXISTS (
    SELECT 1 FROM evidence e JOIN sources src ON src.id = e.source_id
    WHERE e.story_id = s.id AND
        (src.review_status <> 'approved' OR NOT src.allow_storage OR NOT src.allow_display)
);
