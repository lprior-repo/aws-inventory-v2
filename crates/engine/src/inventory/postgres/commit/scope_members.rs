use crate::inventory::work::ownership_scope_bytes;
use crate::inventory::{PageCommit, StoreError};
use sqlx::{Postgres, Transaction};

// One statement per page. DISTINCT collapses repeated (child, member) pairs
// because ON CONFLICT DO UPDATE may not touch the same row twice in a statement;
// every duplicate carries identical values, so keeping one is equivalent.
const UPSERT: &str = "WITH input AS (SELECT DISTINCT child,member FROM UNNEST($5::bytea[],$6::text[]) u(child,member)), current_plan AS (SELECT authority_fingerprint,selection_mode,plan_complete,plan_version=1 AND planned_count=(SELECT count(*) FROM inventory.sweep_plan_scopes WHERE sweep_id=$4) AS complete_count FROM inventory.sweep_plans WHERE sweep_id=$4) INSERT INTO inventory.scope_members(account,region,scope_key,child_scope,member_id,work_scope_key,planned_root_scope_key,authority_fingerprint,missing_complete,observed_sweep) SELECT $1::text,$2::text,$3::bytea,i.child,i.member,$7,CASE WHEN p.selection_mode='full' AND p.plan_complete AND p.complete_count THEN $8 ELSE NULL END,CASE WHEN p.selection_mode='full' AND p.plan_complete AND p.complete_count THEN p.authority_fingerprint ELSE NULL END,0,$4::text FROM input i LEFT JOIN current_plan p ON true ON CONFLICT(account,region,scope_key,child_scope,member_id) DO UPDATE SET missing_complete=0,observed_sweep=excluded.observed_sweep,work_scope_key=excluded.work_scope_key,planned_root_scope_key=COALESCE(excluded.planned_root_scope_key,scope_members.planned_root_scope_key),authority_fingerprint=COALESCE(excluded.authority_fingerprint,scope_members.authority_fingerprint)";

pub(super) async fn persist(
    tx: &mut Transaction<'_, Postgres>,
    page: &PageCommit,
    source_key: &[u8],
) -> Result<(), StoreError> {
    let mut child_keys = Vec::new();
    let mut members = Vec::new();
    for child in &page.children {
        let Some(member) = &child.scope_member else {
            continue;
        };
        child_keys.push(ownership_scope_bytes(child.scope(), &child.bindings)?);
        members.push(member.as_str());
    }
    if members.is_empty() {
        return Ok(());
    }
    let work_scope = crate::inventory::work::transitions::encode_scope(page.lease.scope())?;
    let lineage = crate::inventory::postgres::work::load_work_scope_lineage(
        tx,
        page.lease.sweep(),
        &work_scope,
    )
    .await?;
    sqlx::query(UPSERT)
        .bind(page.lease.scope().account().as_str())
        .bind(page.lease.scope().region().as_str())
        .bind(source_key)
        .bind(page.lease.sweep().as_str())
        .bind(child_keys)
        .bind(members)
        .bind(&work_scope)
        .bind(lineage.as_ref().map(|(_, root)| root.as_slice()))
        .bind(
            lineage
                .as_ref()
                .map(|(fingerprint, _)| fingerprint.as_slice()),
        )
        .execute(&mut **tx)
        .await?;
    Ok(())
}
