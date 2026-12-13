use super::*;
use crate::execution::test_transport::{Resources, TestResult};
use crate::sdk_test_support::SdkReplay;
use inventory_engine::inventory::SchemaRegistry;

const SERVICE: &str = "lookoutequipment";
const OPERATIONS: [&str; 5] = [
    "ListDatasets",
    "ListInferenceSchedulers",
    "ListLabelGroups",
    "ListModels",
    "ListRetrainingSchedulers",
];

#[test]
fn shutdown_overrides_published_endpoints_only_for_the_retired_service() {
    use super::super::super::availability::retired_service;
    assert_eq!(retired_service(SERVICE), Some(SERVICE));
    for other in ["lookoutequipment-v2", "glue", "sagemaker", "lookoutmetrics"] {
        assert_eq!(retired_service(other), None);
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn retired_roots_stay_durable_and_only_custom_endpoints_can_claim_them() -> TestResult {
    let bytes = crate::execution::test_catalog::compile(
        SERVICE,
        "2020-12-15",
        &OPERATIONS,
        None,
        |_, _| Ok(()),
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let regions = [
        Region::parse("ap-northeast-2")?,
        Region::parse("eu-west-1")?,
        Region::parse("us-east-1")?,
    ];
    let progress = crate::control::Progress::new(None);
    let replay = SdkReplay::new_loopback([]).await?;
    let aws = Resources::new("us-east-1").await?;
    let custom = Resources::with_endpoint("us-east-1", replay.endpoint(), replay.ca_pem()).await?;
    for (name, resources, expected) in [("shutdown", &aws, 0_u64), ("override", &custom, 15)] {
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let (database, store) = crate::test_store::create(registry).await?;
        let pool = crate::test_store::reader(&database).await?;
        let context = resources.runtime(&catalog, &store, &progress)?;
        let sweep = SweepId::new(name.to_owned())?;
        let counts = seed_enumerations(&context, &sweep, &regions).await?;
        assert_eq!(counts.scheduled, expected);
        let excluded: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM scope_outcomes WHERE sweep_id=$1 AND outcome='unobserved' AND detail=$2",
        ).bind(name).bind(WorkSpec::REGION_UNAVAILABLE_DETAIL).fetch_one(&pool).await?;
        let work: i64 = sqlx::query_scalar("SELECT count(*) FROM work_queue WHERE sweep_id=$1")
            .bind(name)
            .fetch_one(&pool)
            .await?;
        assert_eq!(work, 15);
        if expected == 0 {
            assert_eq!(counts.retired.get(SERVICE), Some(&15));
            assert_eq!(excluded, 15);
            assert_eq!(counts.unavailable, 15);
            assert!(store.claim(&sweep, 1, 60_000).await?.is_none());
        } else {
            assert!(counts.retired.is_empty());
            assert_eq!(excluded, 0);
            assert_eq!(counts.unavailable, 0);
            let mut claimed = std::collections::BTreeSet::new();
            for _ in 0..expected {
                let lease = store
                    .claim(&sweep, 1, 60_000)
                    .await?
                    .ok_or("missing emulator lease")?;
                assert!(claimed.insert((
                    lease.scope().operation().as_str().to_owned(),
                    lease.scope().region().as_str().to_owned()
                )));
            }
            for operation in OPERATIONS {
                for region in &regions {
                    assert!(claimed.contains(&(operation.to_owned(), region.as_str().to_owned())));
                }
            }
        }
        pool.close().await;
        store.close().await;
        database.finish().await?;
    }
    Ok(())
}
