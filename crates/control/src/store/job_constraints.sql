DO $control_job_checks$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint
        WHERE conname = 'fleet_control_job_invariants_v1'
          AND conrelid = 'inventory.fleet_control_jobs'::regclass
    ) THEN
        ALTER TABLE inventory.fleet_control_jobs
            ADD CONSTRAINT fleet_control_job_invariants_v1 CHECK (
                (owner IS NULL) = (owner_epoch IS NULL)
                AND (state = 1) = (owner IS NOT NULL)
                AND (owner_epoch IS NULL OR owner_epoch >= 0)
                AND (started_ms IS NULL OR finished_ms IS NULL OR finished_ms >= started_ms)
                AND (error_code IS NULL OR octet_length(error_code) BETWEEN 1 AND 64)
            ) NOT VALID;
    END IF;
END
$control_job_checks$;
