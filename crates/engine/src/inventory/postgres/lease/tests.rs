use super::{CLAIM, encode_scope};
use crate::inventory::SweepId;
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use sqlx::{Connection, Row, postgres::PgConnection};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[test]
fn claim_batch_preserves_claim_precedence_and_completion_depth() -> TestResult {
    for count in [1_usize, 16, 256] {
        let sweep = SweepId::new("ordered-claims".to_owned())?;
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
        let inner_leases = super::finish_claim_batch(leases, Some(999));
        assert_eq!(inner_leases.len(), count);
        assert!(
            inner_leases
                .windows(2)
                .all(|pair| pair[0].scope() > pair[1].scope())
        );
        assert_eq!(
            inner_leases.first().and_then(|lease| lease.pending_work),
            Some(999)
        );
        assert!(
            inner_leases
                .iter()
                .skip(1)
                .all(|lease| lease.pending_work.is_none())
        );
        for (lease, index) in inner_leases.iter().zip((0..count).rev()) {
            assert_eq!(lease.generation(), i64::try_from(index)?);
            assert_eq!(lease.lease_until_ms, 20_000 + i64::try_from(index)?);
        }
    }
    Ok(())
}

fn catalog_registry() -> TestResult<crate::inventory::SchemaRegistry> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog");
    let bytes = std::fs::read(path)?;
    let catalog = crate::inventory::CompleteCatalog::from_bytes(&bytes)?;
    Ok(crate::inventory::SchemaRegistry::from_complete(&catalog)?)
}

fn reviewed_scope(operation: &str) -> TestResult<ScopeKey> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse(operation)?,
        None,
    )?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
async fn production_bulk_claim_batch_returns_cold_chain_before_independent_leaves_and_skips_ineligible()
-> TestResult {
    use crate::inventory::{DatabaseUrl, PgStore, PgWriteConfig, WorkSpec};

    let database = inventory_harness::postgres::TestDatabase::create(
        &inventory_harness::postgres::admin_url()?,
    )
    .await?;
    let result = async {
        let url = DatabaseUrl::parse(database.url())?;
        let store =
            PgStore::create_fresh(&url, catalog_registry()?, PgWriteConfig::default()).await?;
        let sweep = SweepId::new("cold-chain-priority".to_owned())?;
        let mut works = Vec::with_capacity(258);
        for index in 0..256 {
            let scope =
                reviewed_scope("DescribeInstances")?.with_branch(format!("leaf-{index}"))?;
            works.push(WorkSpec::new(sweep.clone(), scope, None, Vec::new())?);
        }
        let mut ineligible = WorkSpec::new(
            sweep.clone(),
            reviewed_scope("DescribeSubnets")?,
            None,
            Vec::new(),
        )?;
        ineligible.mark_region_unavailable();
        ineligible.prioritize_cold_start();
        works.push(ineligible);
        let mut chain = WorkSpec::new(
            sweep.clone(),
            reviewed_scope("DescribeVpcs")?,
            None,
            Vec::new(),
        )?;
        chain.prioritize_cold_start();
        works.push(chain);
        store.seed_works(&works).await?;

        let claimed = store.claim_batch_with_depth(&sweep, 1, 60_000, 257).await?;
        assert_eq!(claimed.len(), 257);
        assert_eq!(
            claimed
                .first()
                .map(|lease| lease.scope().operation().as_str()),
            Some("DescribeVpcs")
        );
        assert!(
            claimed
                .iter()
                .skip(1)
                .all(|lease| lease.scope().operation().as_str() == "DescribeInstances")
        );
        assert!(claimed.iter().all(|lease| lease.generation() == 1));
        assert_eq!(
            claimed
                .first()
                .and_then(crate::inventory::WorkLease::pending_work),
            Some(257)
        );
        assert!(
            claimed
                .get(1)
                .is_some_and(|lease| lease.pending_work().is_none())
        );
        store.close().await;
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    let cleanup = database.finish().await;
    result?;
    cleanup?;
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
