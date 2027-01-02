use super::ScopeFinish;
use crate::inventory::work::transitions::encode_scope;
use crate::inventory::work::{ownership_scope_bytes, persisted_scope};
use crate::inventory::{StoreError, SweepId, WorkSpec};
use inventory_core::inventory::ScopeOutcome;
use sqlx::{Postgres, Transaction};

pub(super) async fn persist(
    tx: &mut Transaction<'_, Postgres>,
    item: &ScopeFinish,
    previous_sweep: &SweepId,
) -> Result<(), StoreError> {
    let lease = &item.lease;
    let current_scope = encode_scope(lease.scope())?;
    let parent_scope = encode_scope(lease.scope().parent().ok_or(StoreError::Invalid("carried scope has no parent"))?)?;
    let source = ownership_scope_bytes(lease.scope(), lease.bindings())?;
    let previous = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, String)>(
        "SELECT w.bindings,w.context,o.outcome FROM inventory.work_queue w JOIN inventory.scope_outcomes o ON o.sweep_id=w.sweep_id AND o.scope_key=w.scope_key JOIN inventory.sweeps s ON s.sweep_id=w.sweep_id JOIN inventory.sweep_plans p ON p.sweep_id=w.sweep_id JOIN inventory.sweep_plans current_plan ON current_plan.sweep_id=$2 WHERE w.sweep_id=$1 AND w.scope_key=$3 AND s.account=$4 AND s.completed=1 AND w.state=2 AND w.generation>0 AND w.authority_generation=w.generation AND w.last_complete>=0 AND o.outcome='complete' AND p.selection_mode='full' AND p.plan_complete AND p.planned_count=(SELECT count(*) FROM inventory.sweep_plan_scopes roots WHERE roots.sweep_id=p.sweep_id) AND current_plan.selection_mode='full' AND current_plan.plan_complete AND current_plan.authority_fingerprint=p.authority_fingerprint AND EXISTS(SELECT 1 FROM inventory.scope_members member WHERE member.child_scope=$6 AND member.work_scope_key=w.scope_key AND member.observed_sweep=w.sweep_id AND member.missing_complete=0 AND member.completed_sweep='') AND NOT EXISTS(SELECT 1 FROM inventory.work_queue incomplete WHERE incomplete.sweep_id=w.sweep_id AND incomplete.generation>0 AND (incomplete.state<>2 OR incomplete.authority_generation<>incomplete.generation OR NOT EXISTS(SELECT 1 FROM inventory.scope_outcomes done WHERE done.sweep_id=incomplete.sweep_id AND done.scope_key=incomplete.scope_key AND (done.outcome='complete' OR (done.outcome='unobserved' AND done.detail=$5)))))",
    )
    .bind(previous_sweep.as_str())
    .bind(lease.sweep().as_str())
    .bind(&current_scope)
    .bind(lease.scope().account().as_str())
    .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
    .bind(&source)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StoreError::Invalid(
        "previous scope is not a compatible complete authority",
    ))?;
    if previous.0 != lease.bindings()
        || previous.1 != lease.context()
        || previous.2 != ScopeOutcome::Complete.as_str()
    {
        return Err(StoreError::Invalid("previous scope identity differs"));
    }
    let current = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Option<Vec<u8>>)>(
        "SELECT bindings,context,admitted_by_scope FROM inventory.work_queue WHERE sweep_id=$1 AND scope_key=$2 AND state=1 AND generation>0 AND authority_generation=generation",
    )
    .bind(lease.sweep().as_str())
    .bind(&current_scope)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StoreError::StaleLease)?;
    if current.0 != lease.bindings() || current.1 != lease.context() {
        return Err(StoreError::StaleLease);
    }
    if persisted_scope(&current_scope)? != *lease.scope() {
        return Err(StoreError::Invalid("current scope key differs"));
    }
    if current.2.is_none() {
        return Err(StoreError::Invalid(
            "carried child scope has no admitting parent",
        ));
    }
    let Some((fingerprint, root)) = crate::inventory::postgres::work::load_work_scope_lineage(
        tx,
        lease.sweep(),
        &current_scope,
    )
    .await?
    else {
        return Err(StoreError::Invalid(
            "current scope has no full-sweep authority",
        ));
    };
    let resources = sqlx::query(
        "UPDATE inventory.resource_scopes SET observed_sweep=$1,work_scope_key=$2,planned_root_scope_key=$3,authority_fingerprint=$4,missing_complete=0,completed_sweep='' WHERE scope_key=$5 AND work_scope_key=$6 AND observed_sweep=$7 AND missing_complete=0 AND completed_sweep=''",
    )
    .bind(lease.sweep().as_str())
    .bind(&current_scope)
    .bind(&root)
    .bind(fingerprint.as_slice())
    .bind(&source)
    .bind(&current_scope)
    .bind(previous_sweep.as_str())
    .execute(&mut **tx)
    .await?
    .rows_affected();
    let members = sqlx::query(
        "UPDATE inventory.scope_members SET observed_sweep=$1,work_scope_key=$2,planned_root_scope_key=$3,authority_fingerprint=$4,missing_complete=0,completed_sweep='' WHERE child_scope=$5 AND work_scope_key=$6 AND observed_sweep=$7 AND missing_complete=0 AND completed_sweep=''",
    )
    .bind(lease.sweep().as_str())
    .bind(&parent_scope)
    .bind(&root)
    .bind(fingerprint.as_slice())
    .bind(&source)
    .bind(&parent_scope)
    .bind(previous_sweep.as_str())
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if resources == 0 || members == 0 {
        return Err(StoreError::Invalid(
            "previous scope has no carried resource or membership authority",
        ));
    }
    sqlx::query(
        "UPDATE inventory.tag_observations SET selected_sweep=$1,observation_sweep=$1,dedicated_sweep=$1 WHERE observation_scope=$2 AND observation_sweep=$3 AND selected_sweep=$3",
    )
    .bind(lease.sweep().as_str())
    .bind(&source)
    .bind(previous_sweep.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}
