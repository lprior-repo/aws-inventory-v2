use super::{CLAIM, encode_scope};
use crate::inventory::SweepId;
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use sqlx::{Connection, Row, postgres::PgConnection};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[test]
fn claim_batch_sort_keeps_depth_on_first_output_and_preserves_leases() -> TestResult {
    for count in [1_usize, 16, 256] {
        let sweep = SweepId::new("sorted-claims".to_owned())?;
        let mut leases = Vec::with_capacity(count);
        for index in (0..count).rev() {
            let operation = OperationId::parse(&format!("Op{index:03}"))?;
            let scope = ScopeKey::new(
                AccountId::parse("123456789012")?,
                Region::Global,
                ServiceId::parse("fixture")?,
                operation,
                None,
            )?;
            leases.push(crate::inventory::WorkLease {
                sweep: sweep.clone(),
                payload: crate::inventory::work::LeasePayload::shared(
                    scope,
                    Vec::new(),
                    Vec::new(),
                ),
                generation: i64::try_from(index)?,
                token: None,
                lease_until_ms: 20_000 + i64::try_from(index)?,
                pending_work: None,
                coordinator: None,
            });
        }
        let leases = super::finish_claim_batch(leases, Some(999));
        assert_eq!(leases.len(), count);
        assert!(
            leases
                .windows(2)
                .all(|pair| pair[0].scope() < pair[1].scope())
        );
        assert_eq!(
            leases.first().and_then(|lease| lease.pending_work),
            Some(999)
        );
        assert!(
            leases
                .iter()
                .skip(1)
                .all(|lease| lease.pending_work.is_none())
        );
        for (index, lease) in leases.iter().enumerate() {
            assert_eq!(lease.generation(), i64::try_from(index)?);
            assert_eq!(lease.lease_until_ms, 20_000 + i64::try_from(index)?);
        }
    }
    Ok(())
}

fn scope(operation: &str) -> TestResult<ScopeKey> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::Global,
        ServiceId::parse("fixture")?,
        OperationId::parse(operation)?,
        None,
    )?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_candidate_claim_uses_md5_uuid_priority_before_encoded_scope() -> TestResult {
    let admin = inventory_harness::postgres::admin_url()?;
    let database = inventory_harness::postgres::TestDatabase::create(&admin).await?;
    let result = async {
        let mut conn = PgConnection::connect(database.url()).await?;
        sqlx::query("CREATE SCHEMA inventory")
            .execute(&mut conn)
            .await?;
        sqlx::query("SET search_path TO inventory, public")
            .execute(&mut conn)
            .await?;
        sqlx::query(
            "CREATE TABLE inventory.work_queue (
                sweep_id text NOT NULL, scope_key bytea NOT NULL, token bytea,
                bindings bytea NOT NULL, context bytea NOT NULL, state bigint NOT NULL,
                generation bigint NOT NULL, authority_generation bigint NOT NULL,
                authority_complete bigint NOT NULL, lease_until bigint NOT NULL,
                last_complete bigint NOT NULL, early_start boolean NOT NULL DEFAULT false, PRIMARY KEY(sweep_id,scope_key))",
        )
        .execute(&mut conn)
        .await?;
        let sweep = SweepId::new("md5-order".to_owned())?;
        for operation in ["A", "B", "C"] {
            let key = encode_scope(&scope(operation)?)?;
            sqlx::query("INSERT INTO inventory.work_queue(sweep_id,scope_key,token,bindings,context,state,generation,authority_generation,authority_complete,lease_until,last_complete) VALUES($1,$2,NULL,$3,'',0,0,0,0,0,-1)")
                .bind(sweep.as_str())
                .bind(key)
                .bind(Vec::<u8>::new())
                .execute(&mut conn)
                .await?;
        }
        let rows = sqlx::query(CLAIM)
            .bind(sweep.as_str())
            .bind(60_000_i64)
            .bind(1_i64)
            .fetch_all(&mut conn)
            .await?;
        assert_eq!(rows.len(), 1);
        let selected = rows
            .first()
            .ok_or("claim returned no row")?
            .try_get::<Vec<u8>, _>("scope_key")?;
        assert_eq!(selected, encode_scope(&scope("B")?)?);
        let deadline: i64 = rows
            .first()
            .ok_or("claim returned no row")?
            .try_get("lease_until")?;
        let now: i64 =
            sqlx::query_scalar("SELECT (EXTRACT(EPOCH FROM clock_timestamp()) * 1000)::bigint")
                .fetch_one(&mut conn)
                .await?;
        assert!(deadline > now, "claim deadline is not in the server future");
        conn.close().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    let cleanup = database.finish().await;
    result?;
    cleanup?;
    Ok(())
}
