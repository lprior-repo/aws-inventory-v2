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
    assert_eq!(retired_service("iotthingsgraph"), Some("iotthingsgraph"));
    for other in [
        "lookoutequipment-v2",
        "glue",
        "sagemaker",
        "lookoutmetrics",
        "iot",
    ] {
        assert_eq!(retired_service(other), None);
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn retired_roots_stay_durable_and_only_custom_endpoints_can_claim_them() -> TestResult {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?.select_services(&[SERVICE.to_owned()])?;
    for operation in OPERATIONS {
        let plan = catalog
            .lookup(SERVICE, operation)
            .ok_or("missing retired plan")?;
        assert_eq!(
            plan.endpoint_class(),
            inventory_core::catalog::runtime::EndpointClass::Regional
        );
        assert!(matches!(
            plan.routing(),
            inventory_core::catalog::runtime::RequestRouting::Regional
        ));
    }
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
        let counts = seed_enumerations(&context, &sweep, &regions, async |_| Ok(()), drop).await?;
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
            assert_emulator_claims(&store, &sweep, expected, &regions).await?;
        }
        pool.close().await;
        store.close().await;
        database.finish().await?;
    }
    Ok(())
}

async fn assert_emulator_claims(
    store: &inventory_engine::inventory::PgStore,
    sweep: &SweepId,
    expected: u64,
    regions: &[Region],
) -> TestResult {
    let mut claimed = std::collections::BTreeSet::new();
    for _ in 0..expected {
        let lease = store
            .claim(sweep, 1, 60_000)
            .await?
            .ok_or("missing emulator lease")?;
        assert!(claimed.insert((
            lease.scope().operation().as_str().to_owned(),
            lease.scope().region().as_str().to_owned()
        )));
    }
    for operation in OPERATIONS {
        for region in regions {
            assert!(claimed.contains(&(operation.to_owned(), region.as_str().to_owned())));
        }
    }
    Ok(())
}

#[test]
fn discovery_and_retirement_follow_the_compiled_root_route() -> TestResult {
    use super::super::super::availability;
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let home = RegionId::parse("us-east-1")?;
    let account = AccountId::parse("123456789012")?;
    for (service, operation, at_home) in [
        ("timestream-query", "ListScheduledQueries", true),
        ("timestream-write", "ListDatabases", true),
        ("timestream-write", "ListBatchLoadTasks", true),
        ("mpa", "ListIdentitySources", true),
        ("mpa", "ListApprovalTeams", true),
        ("iotthingsgraph", "SearchFlowTemplates", false),
        ("ec2", "DescribeElasticGpus", false),
        ("ec2", "DescribeMovingAddresses", false),
    ] {
        let plan = catalog
            .lookup(service, operation)
            .ok_or("missing root plan")?;
        for (region, excluded) in [("us-east-1", !at_home), ("eu-west-2", true)] {
            let service_id = ServiceId::parse(service)?;
            let operation_id = OperationId::parse(operation)?;
            let (scope, _) = root_input(
                &RootOperation {
                    account: &account,
                    home: &home,
                    service: &service_id,
                    operation: &operation_id,
                },
                plan,
                None,
                Region::parse(region)?,
            )?;
            assert_eq!(
                availability::excludes(plan, &scope),
                excluded,
                "{service}:{operation} in {region}"
            );
        }
    }
    Ok(())
}

#[test]
fn compiled_publisher_plans_keep_supported_regions_and_exclude_only_reviewed_gaps() -> TestResult {
    use super::super::super::availability;
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let home = RegionId::parse("us-east-1")?;
    let account = AccountId::parse("123456789012")?;
    for op in ["ListPublishers", "ListPublisherAssociations"] {
        let plan = catalog
            .lookup("agent-registry-control", op)
            .ok_or("missing publisher plan")?;
        for (region, excluded) in [
            ("us-east-1", false),
            ("eu-west-1", false),
            ("ap-northeast-1", false),
            ("ca-central-1", false),
            ("ap-northeast-2", true),
            ("ap-south-1", true),
            ("ap-southeast-1", true),
            ("eu-north-1", true),
            ("sa-east-1", true),
        ] {
            let service = ServiceId::parse(plan.service_name())?;
            let operation = OperationId::parse(plan.operation_name())?;
            let (scope, _) = root_input(
                &RootOperation {
                    account: &account,
                    home: &home,
                    service: &service,
                    operation: &operation,
                },
                plan,
                None,
                Region::parse(region)?,
            )?;
            assert_eq!(
                availability::excludes(plan, &scope),
                excluded,
                "{op} in {region}"
            );
        }
    }
    Ok(())
}

const SUPPLY_SUPPORTED: [&str; 5] = [
    "us-east-1",
    "us-west-2",
    "eu-west-1",
    "eu-central-1",
    "ap-southeast-2",
];
const SUPPLY_UNSUPPORTED: [&str; 12] = [
    "ap-northeast-2",
    "ap-northeast-1",
    "ap-northeast-3",
    "ap-southeast-1",
    "ap-south-1",
    "ca-central-1",
    "eu-north-1",
    "eu-west-2",
    "eu-west-3",
    "sa-east-1",
    "us-east-2",
    "us-west-1",
];

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn supply_chain_records_all_regions_but_only_claims_supported_instance_roots() -> TestResult {
    use std::collections::BTreeSet;

    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog =
        RuntimeCatalog::from_bytes(&bytes)?.select_services(&["supplychain".to_owned()])?;
    let regions = SUPPLY_SUPPORTED
        .into_iter()
        .chain(SUPPLY_UNSUPPORTED)
        .map(Region::parse)
        .collect::<Result<Vec<_>, _>>()?;
    let aws = Resources::new("us-east-1").await?;
    let replay = SdkReplay::new_loopback([]).await?;
    let custom = Resources::with_endpoint("us-east-1", replay.endpoint(), replay.ca_pem()).await?;
    let progress = crate::control::Progress::new(None);
    for (name, resources, excluded) in [("regional", &aws, 12_u64), ("loopback", &custom, 0)] {
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let (database, store) = crate::test_store::create(registry).await?;
        let pool = crate::test_store::reader(&database).await?;
        let context = resources.runtime(&catalog, &store, &progress)?;
        let sweep = SweepId::new(name.to_owned())?;
        for _ in 0..2 {
            let counts =
                seed_enumerations(&context, &sweep, &regions, async |_| Ok(()), drop).await?;
            assert_eq!(counts.scheduled, if excluded == 0 { 17 } else { 5 });
            assert_eq!(counts.unavailable, excluded);
            assert!(counts.retired.is_empty());
        }
        let (total, unobserved): (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM work_queue WHERE sweep_id=$1),
             count(*) FROM scope_outcomes WHERE sweep_id=$1 AND outcome='unobserved' AND detail=$2",
        )
        .bind(name)
        .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
        .fetch_one(&pool)
        .await?;
        assert_eq!(total, 17);
        assert_eq!(unobserved, i64::try_from(excluded)?);
        let mut expected = BTreeSet::from(SUPPLY_SUPPORTED);
        if excluded == 0 {
            expected.extend(SUPPLY_UNSUPPORTED);
        }
        while let Some(lease) = store.claim(&sweep, 1, 60_000).await? {
            assert_eq!(lease.scope().service().as_str(), "supplychain");
            assert_eq!(lease.scope().operation().as_str(), "ListInstances");
            assert!(
                expected.remove(lease.scope().region().as_str()),
                "unexpected or duplicate lease"
            );
        }
        assert!(expected.is_empty(), "missing leases for {expected:?}");
        pool.close().await;
        store.close().await;
        database.finish().await?;
    }
    Ok(())
}
