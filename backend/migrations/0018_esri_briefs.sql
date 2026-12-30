-- Individually reviewed open-access reports. No scheduled adapter or model grant.
INSERT INTO sources (id, name, kind, terms_url, license_url, attribution, review_status,
                     reviewed_at, next_review_at, allow_storage, allow_display, allow_ai, enabled)
VALUES ('esri', 'Economic and Social Research Institute', 'editorial',
        'https://www.esri.ie/system/files/publications/SUSTAT149.pdf#page=2',
        'https://creativecommons.org/licenses/by/4.0/',
        'Economic and Social Research Institute (ESRI)', 'approved',
        DATE '2026-12-29', DATE '2027-03-28', true, true, false, false);
