-- Individually reviewed original English-language reporting. The registry
-- grant excludes publisher bodies, third-party material, polling and AI.
INSERT INTO sources (id, name, kind, terms_url, license_url, attribution, review_status,
                     reviewed_at, next_review_at, allow_storage, allow_display, allow_ai, enabled)
VALUES ('global-voices', 'Global Voices', 'editorial',
        'https://globalvoices.org/about/global-voices-attribution-policy/',
        'https://creativecommons.org/licenses/by/3.0/',
        'Global Voices', 'approved', DATE '2026-12-28', DATE '2027-03-28',
        true, true, false, false);
