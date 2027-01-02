use super::{CLAIM, encode_scope};
use crate::inventory::{
    DatabaseUrl, FleetLease, FleetOwner, InventoryStore, PgFleetStore, PgStore, PgWriteConfig,
    StoreError, SweepId, WorkLease, WorkSpec,
};
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use md5::{Digest, Md5};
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
#[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
async fn pg_fleet_store_claim_dispatch_preserves_order_and_depth_at_batch_boundaries() -> TestResult
{
    let database = inventory_harness::postgres::TestDatabase::create(
        &inventory_harness::postgres::admin_url()?,
    )
    .await?;
    let result = async {
        let store = PgStore::create_fresh(
            &DatabaseUrl::parse(database.url())?,
            catalog_registry()?,
            PgWriteConfig::default(),
        )
        .await?;
        let cases = [
            (1_u16, false),
            (1, true),
            (256, false),
            (256, true),
            (257, false),
            (257, true),
        ];
        for (case, (limit, with_depth)) in cases.into_iter().enumerate() {
            let account = AccountId::parse(&format!("12345678901{case}"))?;
            let (sweep, guard, expected) =
                fleet_queue(&store, &format!("fleet-dispatch-{case}"), account, 257).await?;
            let fleet = store.fleet_store(&guard);
            let claimed = if with_depth {
                fleet
                    .claim_batch_with_depth(&sweep, 1, 60_000, limit)
                    .await?
            } else {
                fleet.claim_batch(&sweep, 1, 60_000, limit).await?
            };
            assert_eq!(claimed.len(), usize::from(limit).min(expected.len()));
            assert_fleet_leases(&store, &fleet, &claimed).await?;
            assert_eq!(
                claimed
                    .iter()
                    .map(|lease| lease.scope())
                    .collect::<Vec<_>>(),
                expected.iter().take(claimed.len()).collect::<Vec<_>>()
            );
            if with_depth {
                assert_eq!(
                    claimed.first().and_then(|lease| lease.pending_work()),
                    Some(u64::try_from(expected.len())?)
                );
                assert!(
                    claimed
                        .iter()
                        .skip(1)
                        .all(|lease| lease.pending_work().is_none())
                );
            } else {
                assert!(claimed.iter().all(|lease| lease.pending_work().is_none()));
            }
        }
        store.close().await;
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    let cleanup = database.finish().await;
    result?;
    cleanup?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
async fn pg_fleet_store_zero_claim_limit_returns_exact_error_without_mutation() -> TestResult {
    let database = inventory_harness::postgres::TestDatabase::create(
        &inventory_harness::postgres::admin_url()?,
    )
    .await?;
    let result = async {
        let store = PgStore::create_fresh(
            &DatabaseUrl::parse(database.url())?,
            catalog_registry()?,
            PgWriteConfig::default(),
        )
        .await?;
        let account = AccountId::parse("123456789012")?;
        let (sweep, guard, _) = fleet_queue(&store, "fleet-zero-limit", account, 3).await?;
        let fleet = store.fleet_store(&guard);
        let before = queue_state(&store, &sweep).await?;
        assert!(matches!(
            fleet.claim_batch(&sweep, 1, 60_000, 0).await,
            Err(StoreError::Invalid("claim batch limit is zero"))
        ));
        assert_eq!(queue_state(&store, &sweep).await?, before);
        assert!(matches!(
            fleet.claim_batch_with_depth(&sweep, 1, 60_000, 0).await,
            Err(StoreError::Invalid("claim batch limit is zero"))
        ));
        assert_eq!(queue_state(&store, &sweep).await?, before);
        store.close().await;
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    let cleanup = database.finish().await;
    result?;
    cleanup?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
async fn pg_fleet_store_stale_guard_after_takeover_preserves_queue() -> TestResult {
    let database = inventory_harness::postgres::TestDatabase::create(
        &inventory_harness::postgres::admin_url()?,
    )
    .await?;
    let result = async {
        let store = PgStore::create_fresh(
            &DatabaseUrl::parse(database.url())?,
            catalog_registry()?,
            PgWriteConfig::default(),
        )
        .await?;
        let account = AccountId::parse("123456789012")?;
        let (sweep, stale, _) = fleet_queue(&store, "fleet-takeover", account, 3).await?;
        let stale_fleet = store.fleet_store(&stale);
        assert_eq!(
            stale_fleet.claim_batch(&sweep, 1, 60_000, 1).await?.len(),
            1
        );
        let before = queue_state(&store, &sweep).await?;
        store.release_fleet(&stale).await?;
        let replacement_owner = FleetOwner::parse("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb")?;
        let replacement = store
            .claim_fleet(
                stale.account(),
                &replacement_owner,
                stale.contract_hash(),
                60_000,
            )
            .await?
            .ok_or("missing replacement coordinator")?;
        assert!(replacement.epoch() > stale.epoch());
        assert!(matches!(
            stale_fleet.claim_batch(&sweep, 1, 60_000, 2).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert_eq!(queue_state(&store, &sweep).await?, before);
        assert!(matches!(
            stale_fleet
                .claim_batch_with_depth(&sweep, 1, 60_000, 2)
                .await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert_eq!(queue_state(&store, &sweep).await?, before);
        assert!(matches!(
            stale_fleet.claim(&sweep, 1, 60_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert!(matches!(
            stale_fleet.claim_with_depth(&sweep, 1, 60_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert_eq!(queue_state(&store, &sweep).await?, before);
        let claimed = store
            .fleet_store(&replacement)
            .claim_with_depth(&sweep, 1, 60_000)
            .await?
            .ok_or("replacement coordinator claimed nothing")?;
        assert_eq!(claimed.pending_work(), Some(3));
        store.close().await;
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    let cleanup = database.finish().await;
    result?;
    cleanup?;
    Ok(())
}

async fn assert_fleet_leases(
    store: &PgStore,
    fleet: &PgFleetStore<'_>,
    claimed: &[WorkLease],
) -> TestResult {
    let now: i64 =
        sqlx::query_scalar("SELECT (EXTRACT(EPOCH FROM clock_timestamp()) * 1000)::bigint")
            .fetch_one(&store.pool)
            .await?;
    for lease in claimed {
        fleet.require_work_coordinator(lease)?;
        assert_eq!(lease.generation(), 1);
        assert!((now + 30_000..=now + 60_000).contains(&lease.lease_until_ms));
    }
    Ok(())
}

async fn fleet_queue(
    store: &PgStore,
    sweep_name: &str,
    account: AccountId,
    count: usize,
) -> TestResult<(SweepId, FleetLease, Vec<ScopeKey>)> {
    let owner = FleetOwner::parse("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa")?;
    let guard = store
        .claim_fleet(&account, &owner, &[7; 32], 60_000)
        .await?
        .ok_or("missing coordinator")?;
    let fleet = store.fleet_store(&guard);
    let sweep = SweepId::new(sweep_name.to_owned())?;
    let region = Region::parse("us-east-1")?;
    let service = ServiceId::parse("ec2")?;
    let operation = OperationId::parse("DescribeInstances")?;
    let root = ScopeKey::new(account, region, service, operation, None)?;
    let mut works = Vec::with_capacity(count);
    for index in (0..count).rev() {
        let scope = root.clone().with_branch(format!("leaf-{index:03}"))?;
        works.push(WorkSpec::new(sweep.clone(), scope, None, Vec::new())?);
    }
    let expected = claim_order(&works)?;
    fleet.seed_works(&works).await?;
    Ok((sweep, guard, expected))
}

fn claim_order(works: &[WorkSpec]) -> TestResult<Vec<ScopeKey>> {
    let mut ordered = Vec::with_capacity(works.len());
    for work in works {
        let encoded = encode_scope(work.scope())?;
        let digest: [u8; 16] = Md5::digest(&encoded).into();
        ordered.push((encoded, digest));
    }
    ordered.sort_by(|left, right| left.1.cmp(&right.1).then_with(|| left.0.cmp(&right.0)));
    ordered
        .into_iter()
        .map(|(encoded, _)| Ok(crate::inventory::decode_scope_key(&encoded)?))
        .collect()
}

type QueueState = (Vec<u8>, i64, i64, i64, i64, i64, i64, bool);

async fn queue_state(store: &PgStore, sweep: &SweepId) -> TestResult<Vec<QueueState>> {
    let rows = sqlx::query(
        "SELECT scope_key,state,generation,authority_generation,authority_complete,lease_until,last_complete,early_start FROM inventory.work_queue WHERE sweep_id=$1 ORDER BY scope_key",
    )
    .bind(sweep.as_str())
    .fetch_all(&store.pool)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok((
                row.try_get("scope_key")?,
                row.try_get("state")?,
                row.try_get("generation")?,
                row.try_get("authority_generation")?,
                row.try_get("authority_complete")?,
                row.try_get("lease_until")?,
                row.try_get("last_complete")?,
                row.try_get("early_start")?,
            ))
        })
        .collect()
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
