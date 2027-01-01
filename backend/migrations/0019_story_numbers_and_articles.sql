-- Readers and their assistants refer to a story by a short public number.
-- Number existing stories in the order their first evidence appeared.
ALTER TABLE stories ADD COLUMN number INTEGER;
UPDATE stories s SET number = ordered.place
FROM (
    SELECT story.id, row_number() OVER (
        ORDER BY (SELECT min(e.published_at) FROM evidence e WHERE e.story_id = story.id)
            NULLS LAST, story.id
    ) AS place
    FROM stories story
) ordered
WHERE ordered.id = s.id;
ALTER TABLE stories ALTER COLUMN number SET NOT NULL;
-- The sequence only moves forward, so a deleted story never gives its number to another one.
ALTER TABLE stories ALTER COLUMN number ADD GENERATED ALWAYS AS IDENTITY;
SELECT setval(pg_get_serial_sequence('stories', 'number'),
              (SELECT COALESCE(max(number), 0) + 1 FROM stories), false);
ALTER TABLE stories ADD CONSTRAINT stories_number_key UNIQUE (number);

-- An optional structured article in both languages. It belongs to the current revision.
ALTER TABLE stories ADD COLUMN article JSONB
    CHECK (article IS NULL OR (jsonb_typeof(article -> 'en') IS NOT DISTINCT FROM 'object'
        AND jsonb_typeof(article -> 'pt-BR') IS NOT DISTINCT FROM 'object'));

-- A replaced view keeps its existing column order. New columns go last.
CREATE OR REPLACE VIEW visible_stories AS
SELECT s.id, s.topic, s.title, s.summary, s.context, s.event_at, s.updated_at, s.revision,
       s.current_value, s.title_pt, s.summary_pt, s.context_pt, s.synthetic,
       NOT EXISTS (
           SELECT 1 FROM evidence e LEFT JOIN source_permissions p ON p.id = e.source_id
           WHERE e.story_id = s.id AND p.ai IS DISTINCT FROM true
       ) AS ai_allowed,
       s.number, s.article
FROM stories s
WHERE NOT EXISTS (SELECT 1 FROM retired_stories r WHERE r.story_id = s.id)
  AND EXISTS (SELECT 1 FROM evidence e WHERE e.story_id = s.id)
  AND NOT EXISTS (
    SELECT 1 FROM evidence e LEFT JOIN source_permissions p ON p.id = e.source_id
    WHERE e.story_id = s.id AND p.display IS DISTINCT FROM true
);
