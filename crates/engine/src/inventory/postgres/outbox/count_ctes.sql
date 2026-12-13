-- Stop old writers before upgrading. They do not maintain the counter.
-- Before downgrading, stop all writers and remove both metadata keys
-- projection_outbox_pending_count and projection_batch_accounting. Their absence
-- forces a fenced recount on upgrade. A plausible stale nonzero count cannot be detected
-- without a physical count. Never clear pending revisions for this repair.
stored AS MATERIALIZED (
    SELECT (SELECT value FROM metadata
            WHERE key='projection_outbox_pending_count') AS value,
           (SELECT resource_key FROM projection_outbox
            ORDER BY resource_key LIMIT 1) AS first_key
), decoded AS MATERIALIZED (
    SELECT first_key, CASE
        WHEN value IS NULL OR octet_length(value)>6 THEN NULL::bigint
        WHEN encode(value,'escape') !~ '^(0|[1-9][0-9]{0,5})$' THEN NULL::bigint
        ELSE convert_from(value,'UTF8')::bigint
    END AS pending
    FROM stored
), trusted AS MATERIALIZED (
    SELECT CASE
        WHEN pending>$1 OR (pending=0)<>(first_key IS NULL) THEN NULL::bigint
        WHEN first_key=decode('00','hex') AND
             (pending<>1 OR EXISTS(SELECT 1 FROM projection_outbox
                                  WHERE resource_key>first_key) OR
              EXISTS(SELECT 1 FROM projection_outbox
                     WHERE resource_key=first_key AND (NOT full_rebuild OR deleted)))
            THEN NULL::bigint
        ELSE pending
    END AS pending
    FROM decoded
)
