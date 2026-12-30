ALTER TABLE sources DROP CONSTRAINT sources_kind_check;
ALTER TABLE sources ADD CONSTRAINT sources_kind_check
    CHECK (kind IN ('fixture', 'official', 'discovery', 'editorial'));

-- Only individually reviewed syntheses. No scheduled adapter or model grant.
INSERT INTO sources (id, name, kind, terms_url, license_url, attribution, review_status,
                     reviewed_at, next_review_at, allow_storage, allow_display, allow_ai, enabled)
VALUES
    ('cso-ireland', 'Central Statistics Office Ireland', 'official',
     'https://www.cso.ie/en/aboutus/whoweare/copyrightpolicy/',
     'https://creativecommons.org/licenses/by/4.0/',
     'Central Statistics Office Ireland', 'approved', DATE '2026-12-28', DATE '2027-03-28',
     true, true, false, false),
    ('oireachtas', 'Houses of the Oireachtas Service', 'official',
     'https://data.oireachtas.ie/ie/oireachtas/corporate/governanceAndReform/2016/2016-03-27_oireachtas-psi-licence-open-data_en.pdf',
     'https://creativecommons.org/licenses/by/4.0/',
     'Houses of the Oireachtas Service', 'approved', DATE '2026-12-28', DATE '2027-03-28',
     true, true, false, false),
    ('eurostat', 'Eurostat', 'official',
     'https://ec.europa.eu/eurostat/help/copyright-notice',
     'https://creativecommons.org/licenses/by/4.0/',
     'European Commission, Eurostat', 'approved', DATE '2026-12-28', DATE '2027-03-28',
     true, true, false, false),
    ('360info', '360info', 'editorial',
     'https://360info.org/about-us/terms-of-use/',
     'https://creativecommons.org/licenses/by/4.0/',
     '360info', 'approved', DATE '2026-12-28', DATE '2027-03-28',
     true, true, false, false);

-- Only show evidence-level licenses for grants that designate a public CC license.
CREATE VIEW evidence_licenses AS
SELECT s.id, s.license_url
FROM sources s JOIN source_permissions p ON p.id=s.id
WHERE p.display AND s.license_url LIKE 'https://creativecommons.org/licenses/%';
