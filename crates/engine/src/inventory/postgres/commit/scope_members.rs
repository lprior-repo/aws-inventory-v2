use crate::inventory::work::ownership_scope_bytes;
use crate::inventory::{PageCommit, StoreError};
use sqlx::{Postgres, Transaction};

// One statement per page. DISTINCT collapses repeated (child, member) pairs
// because ON CONFLICT DO UPDATE may not touch the same row twice in a statement;
// every duplicate carries identical values, so keeping one is equivalent.
const UPSERT: &str = "WITH input AS (\
    SELECT DISTINCT child,member FROM UNNEST($5::bytea[],$6::text[]) u(child,member)) \
    INSERT INTO inventory.scope_members(account,region,scope_key,child_scope,member_id,missing_complete,observed_sweep) \
    SELECT $1::text,$2::text,$3::bytea,i.child,i.member,0,$4::text FROM input i \
    ON CONFLICT(account,region,scope_key,child_scope,member_id) DO UPDATE SET \
    missing_complete=0,observed_sweep=excluded.observed_sweep";

pub(super) async fn persist(
    tx: &mut Transaction<'_, Postgres>,
    page: &PageCommit,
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
    let source = page.lease.scope();
    let source_key = ownership_scope_bytes(source, page.lease.bindings())?;
    sqlx::query(UPSERT)
        .bind(source.account().as_str())
        .bind(source.region().as_str())
        .bind(&source_key)
        .bind(page.lease.sweep().as_str())
        .bind(child_keys)
        .bind(members)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
