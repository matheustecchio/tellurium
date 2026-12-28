-- Grants cover manually reviewed factual syntheses and original links.
-- These sources have no scheduled adapter and are disabled on installation.
INSERT INTO sources (id, name, kind, terms_url, license_url, attribution, review_status,
                     reviewed_at, next_review_at, allow_storage, allow_display, allow_ai, enabled)
VALUES
    ('agencia-brasil', 'Agência Brasil', 'official',
     'https://agenciabrasil.ebc.com.br/sobre',
     'https://agenciabrasil.ebc.com.br/sobre',
     'Agência Brasil · EBC', 'approved', DATE '2026-12-28', DATE '2027-03-28',
     true, true, false, false),
    ('agencia-camara', 'Agência Câmara', 'official',
     'https://www2.camara.leg.br/termo-de-uso-e-politica-de-privacidade/termos-gerais',
     'https://www.camara.leg.br/noticias/58823-camara-estreia-hoje-novo-portal-na-internet/',
     'Agência Câmara · Câmara dos Deputados', 'approved', DATE '2026-12-28', DATE '2027-03-28',
     true, true, false, false);
