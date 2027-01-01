-- Readers use their own assistant. The server no longer runs a model, so it
-- must not keep reader provider keys, private context or model budgets.
DROP TABLE analysis_budgets;
DROP TABLE provider_settings;
DROP VIEW story_model_access;
ALTER TABLE sources DROP COLUMN model_local_only;
