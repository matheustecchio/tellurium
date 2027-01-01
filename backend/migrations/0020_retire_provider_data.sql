-- Run after the operator has retired all legacy rows. SQLx wraps this file in a transaction.
LOCK TABLE provider_settings, analysis_budgets IN ACCESS EXCLUSIVE MODE;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM provider_settings) OR EXISTS (SELECT 1 FROM analysis_budgets) THEN
        RAISE EXCEPTION 'Legacy provider data remains. Follow the provider retirement runbook before applying migration 0020.';
    END IF;
END;
$$;

DROP TABLE analysis_budgets;
DROP TABLE provider_settings;
