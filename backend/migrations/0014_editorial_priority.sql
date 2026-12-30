-- Rank material developments independently of publication count and source volume.
ALTER TABLE developments
    ADD COLUMN editorial_priority TEXT NOT NULL DEFAULT 'routine'
    CHECK (editorial_priority IN ('routine', 'standard', 'consequential', 'urgent'));

-- Preserve the existing newsroom preference without inventing retrospective urgency.
UPDATE developments d SET editorial_priority = 'standard'
FROM evidence e
WHERE e.id = d.evidence_id AND e.story_id = d.story_id
  AND e.source_id IN ('agencia-brasil', 'agencia-camara');
