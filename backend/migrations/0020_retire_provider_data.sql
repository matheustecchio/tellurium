-- Apply through migrate --retire-provider-data. SQLx runs this file in a transaction.
LOCK TABLE provider_settings, analysis_budgets IN ACCESS EXCLUSIVE MODE;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM provider_settings) OR EXISTS (SELECT 1 FROM analysis_budgets) THEN
        RAISE SQLSTATE 'TD020' USING MESSAGE = 'Legacy provider data remains';
    END IF;
END;
$$;

DROP TABLE analysis_budgets;
DROP TABLE provider_settings;
