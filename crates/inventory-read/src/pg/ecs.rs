use super::{ResourceKey, Row, Snapshot, StoreError, validate_page_limit};
use inventory_core::inventory::{OperationId, ScopeKey, ServiceId, page_charge::encode_scope_key};

pub struct InactiveTaskDefinition {
    pub index: usize,
    pub request: Vec<u8>,
    pub record: Vec<u8>,
}

const AVAILABLE: &str = "SELECT bool_and(
    coalesce(has_table_privilege(to_regclass(t), 'SELECT'), false)
    AND NOT coalesce(row_security_active(to_regclass(t)), true))
    AND (SELECT count(*)=2 FROM pg_attribute
         WHERE attrelid=to_regclass('inventory.resource_facets') AND NOT attisdropped
           AND attname IN ('bound_request','source_authority'))
    AND (SELECT count(*)=3 FROM pg_attribute
         WHERE attrelid=to_regclass('inventory.resource_scopes') AND NOT attisdropped
           AND attname IN ('work_scope_key','planned_root_scope_key','authority_fingerprint'))
    FROM unnest(ARRAY['inventory.resource_facets', 'inventory.resource_scopes',
                      'inventory.sweeps', 'inventory.sweep_plans',
                      'inventory.sweep_plan_scopes', 'inventory.scope_outcomes']) t";

const CANDIDATES: &str = "WITH requested AS (
    SELECT * FROM unnest($1::text[], $2::text[], $3::text[], $4::bytea[], $5::bytea[], $6::bytea[])
    WITH ORDINALITY AS req(account, region, id, inactive, active, deleting, ordinal)
), roots AS MATERIALIZED (
    SELECT DISTINCT account, region, inactive, active, deleting FROM requested
), current_scopes AS MATERIALIZED (
    SELECT r.account, r.region, r.inactive, o.sweep_id, w.started_at,
           max(o.observed_at) FILTER (WHERE k.scope_key=r.inactive) AS observed_at
    FROM roots r
    CROSS JOIN LATERAL unnest(ARRAY[r.inactive, r.active, r.deleting]) k(scope_key)
    JOIN inventory.scope_outcomes o ON o.scope_key=k.scope_key AND o.outcome='complete'
    JOIN inventory.sweep_plan_scopes q ON q.scope_key=o.scope_key AND q.sweep_id=o.sweep_id
    JOIN inventory.sweeps w ON w.sweep_id=o.sweep_id AND w.account=r.account
    WHERE o.observed_at>=w.started_at AND w.started_at>=0
      AND (w.ended_at=0 OR o.observed_at<=w.ended_at)
      AND NOT EXISTS (
          SELECT 1 FROM inventory.sweep_plan_scopes pending
          JOIN inventory.sweeps n ON n.sweep_id=pending.sweep_id
          WHERE pending.scope_key=o.scope_key AND pending.sweep_id<>o.sweep_id
            AND n.started_at>=w.started_at)
      AND NOT EXISTS (
          SELECT 1 FROM inventory.scope_outcomes newer
          JOIN inventory.sweeps n ON n.sweep_id=newer.sweep_id
          WHERE newer.scope_key=o.scope_key AND newer.sweep_id<>o.sweep_id
            AND (newer.observed_at>=o.observed_at OR n.started_at>=w.started_at))
    GROUP BY r.account, r.region, r.inactive, o.sweep_id, w.started_at
    HAVING count(DISTINCT k.scope_key)=3
)
SELECT r.ordinal, f.bound_request, f.record
FROM requested r
JOIN current_scopes c USING (account,region,inactive)
JOIN inventory.resource_facets f ON (f.account,f.region,f.kind,f.id,f.source_key)=
    (r.account,r.region,'AWS::ECS::TaskDefinition',r.id,r.inactive)
JOIN inventory.resource_scopes s ON (s.account,s.region,s.kind,s.id,s.scope_key)=
    (f.account,f.region,f.kind,f.id,f.source_key)
JOIN inventory.sweep_plans p ON p.sweep_id=s.observed_sweep AND p.sweep_id=c.sweep_id
JOIN inventory.metadata m ON m.key='catalog_digest' AND m.value=p.catalog_digest
WHERE f.service='ecs' AND f.operation='ListTaskDefinitions'
  AND octet_length(f.bound_request) BETWEEN 1 AND 1024
  AND octet_length(f.record) BETWEEN 1 AND 4096
  AND octet_length(f.source_authority)=32
  AND s.work_scope_key=r.inactive AND s.planned_root_scope_key=r.inactive
  AND s.missing_complete=0 AND s.authority_fingerprint=p.authority_fingerprint
  AND s.last_seen BETWEEN c.started_at AND c.observed_at
  AND p.plan_complete AND p.plan_version=1
  AND NOT EXISTS (
    SELECT 1 FROM inventory.resource_facets other
    WHERE (other.account,other.region,other.kind,other.id)=(f.account,f.region,f.kind,f.id)
      AND (other.service,other.operation,other.source_key)<>(f.service,f.operation,f.source_key))";

fn branch(key: &ResourceKey, status: &str) -> Result<Vec<u8>, StoreError> {
    let scope = ScopeKey::new(
        key.account.clone(),
        key.region.clone(),
        ServiceId::parse("ecs")?,
        OperationId::parse("ListTaskDefinitions")?,
        None,
    )?
    .with_branch(status.to_owned())?;
    encode_scope_key(&scope).map_err(|_| StoreError::StoredRow)
}

impl Snapshot {
    pub async fn inactive_task_definitions(
        &mut self,
        keys: &[ResourceKey],
    ) -> Result<Vec<InactiveTaskDefinition>, StoreError> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        validate_page_limit(keys.len())?;
        if keys
            .iter()
            .any(|key| key.kind.as_str() != "AWS::ECS::TaskDefinition")
        {
            return Err(StoreError::StoredRow);
        }
        if !sqlx::query_scalar::<_, bool>(AVAILABLE)
            .fetch_one(&mut *self.tx)
            .await?
        {
            return Ok(Vec::new());
        }
        let scopes = |status| {
            keys.iter()
                .map(|k| branch(k, status))
                .collect::<Result<Vec<_>, _>>()
        };
        let rows = sqlx::query(CANDIDATES)
            .bind(keys.iter().map(|k| k.account.as_str()).collect::<Vec<_>>())
            .bind(keys.iter().map(|k| k.region.as_str()).collect::<Vec<_>>())
            .bind(keys.iter().map(|k| k.id.as_str()).collect::<Vec<_>>())
            .bind(scopes("INACTIVE")?)
            .bind(scopes("ACTIVE")?)
            .bind(scopes("DELETE_IN_PROGRESS")?)
            .fetch_all(&mut *self.tx)
            .await?;
        rows.iter()
            .map(|r| {
                let index = usize::try_from(r.try_get::<i64, _>("ordinal")?)
                    .ok()
                    .and_then(|i| i.checked_sub(1))
                    .filter(|i| *i < keys.len())
                    .ok_or(StoreError::StoredRow)?;
                Ok(InactiveTaskDefinition {
                    index,
                    request: r.try_get("bound_request")?,
                    record: r.try_get("record")?,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
