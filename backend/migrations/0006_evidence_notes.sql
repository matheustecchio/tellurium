-- A short, authorized observation accompanies each item, even if it did not
-- advance the story. Never store raw article content in these columns.
ALTER TABLE evidence
    ADD COLUMN observation TEXT CHECK (length(observation) BETWEEN 1 AND 4000),
    ADD COLUMN observation_pt TEXT CHECK (length(observation_pt) BETWEEN 1 AND 4000),
    ADD COLUMN date_only BOOLEAN NOT NULL DEFAULT false;

UPDATE evidence e SET observation = d.detail, observation_pt = d.detail_pt
FROM developments d WHERE d.story_id = e.story_id AND d.evidence_id = e.id;
UPDATE evidence SET date_only = true WHERE source_id = 'ecb';

-- The previous three deterministic bulletins predate localized columns.
-- Backfill only those fixture records without altering a cursor or revision.
UPDATE stories SET
    title_pt = COALESCE(title_pt, 'Partida matinal da linha 24'),
    summary_pt = COALESCE(summary_pt, 'Partida às ' || current_value),
    context_pt = COALESCE(context_pt, 'Viagem fictícia da linha 24 de Harbour Square a Northbank em 17/03/2026. O horário de chegada é desconhecido.')
WHERE id = 'route-24' AND synthetic AND current_value IN ('08:15', '08:35');

UPDATE developments SET
    title_pt = COALESCE(title_pt, 'Partida confirmada'),
    detail_pt = COALESCE(detail_pt, 'A partida informada é às ' || new_value || '. O horário de chegada é desconhecido.'),
    new_value_pt = COALESCE(new_value_pt, new_value),
    previous_value_pt = COALESCE(previous_value_pt, previous_value)
WHERE story_id = 'route-24' AND evidence_id IN ('route-24-initial', 'route-24-change');

WITH original(id, departure) AS (
    VALUES ('route-24-initial', '08:15'), ('route-24-duplicate', '08:15'), ('route-24-change', '08:35')
)
UPDATE evidence e SET
    title_pt = COALESCE(e.title_pt, 'Partida da linha 24: ' || original.departure),
    observation = COALESCE(e.observation, 'Reported departure is ' || original.departure || '. Arrival time is unknown.'),
    observation_pt = COALESCE(e.observation_pt, 'A partida informada é às ' || original.departure || '. O horário de chegada é desconhecido.')
FROM original WHERE e.id = original.id AND e.story_id = 'route-24';
