use catalog_tool::overlay;
use super::{
    Server, TestResult,
    server::target,
};
use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use catalog_tool::overlay;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, ProjectionSnapshotRead, ProjectionStore, SchemaRegistry,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use inventory_sweep::{CredentialSource, SweepConfig, SweepControl};

struct TestCredentials;
impl CredentialSource for TestCredentials {
    fn region(&self) -> &str {
        "us-east-1"
    }
    fn credentials_provider(&self) -> SharedCredentialsProvider {
        SharedCredentialsProvider::new(Credentials::new("TEST", "TEST", None, None, "probe-test"))
    }
}

type SweepRead = (inventory_sweep::SweepSummary, Vec<String>, Vec<String>);

fn identity_pool_catalog(evidence: Option<&overlay::SkipEvidence>) -> TestResult<Vec<u8>> {
    let services = [
        ("sts", "sts", "2011-06-15", &["GetCallerIdentity"][..]),
        ("ec2", "ec2", "2016-11-15", &["DescribeRegions"][..]),
        (
            "cognito-identity",
            "cognito-identity",
            "2014-06-30",
            &["ListIdentityPools", "DescribeIdentityPool"][..],
        ),
    ];
    super::catalog::compile_services(&services, |service, operation, plan| {
        if service == "cognito-identity" && operation == "DescribeIdentityPool" {
            plan.tags = None;
            return Ok(());
        }
        if service != "cognito-identity" || operation != "ListIdentityPools" {
            return Ok(());
        }
        if let Some(evidence) = evidence {
            let child = overlay::OperationName::new("DescribeIdentityPool")?;
            plan.skip.push(child.clone());
            plan.skip_evidence.insert(child, evidence.clone());
        }
        Ok(())
    })
}

fn identity_pool_catalog_with_skip() -> TestResult<Vec<u8>> {
    let ordinary = identity_pool_catalog(None)?;
    let catalog = RuntimeCatalog::from_bytes(&ordinary)?;
    let fingerprint = overlay::SkipEvidence::fingerprint(
        &catalog,
        "cognito-identity",
        "ListIdentityPools",
        "DescribeIdentityPool",
    )?;
    let evidence = overlay::SkipEvidence::new(
        "cognito-identity",
        "ListIdentityPools",
        "DescribeIdentityPool",
        &fingerprint,
        "ListIdentityPools.IdentityPools == DescribeIdentityPool.IdentityPoolId; modeled describe members and raw values",
        1,
        "2026-11-24",
    )?;
    identity_pool_catalog(Some(&evidence))
}

fn respond(request: &str) -> TestResult<(u16, &'static str)> {
    match target(request)? {
        "GetCallerIdentity" => Ok((
            200,
            "<GetCallerIdentityResponse><GetCallerIdentityResult><Account>123456789012</Account></GetCallerIdentityResult></GetCallerIdentityResponse>",
        )),
        "DescribeRegions" => Ok((
            200,
            "<DescribeRegionsResponse><regionInfo><item><regionName>us-east-1</regionName></item></regionInfo></DescribeRegionsResponse>",
        )),
        "ListIdentityPools" => Ok((
            200,
            r#"{"IdentityPools":[{"IdentityPoolId":"us-east-1:one","IdentityPoolName":"one"}]}"#,
        )),
        "DescribeIdentityPool" => Ok((
            200,
            r#"{"IdentityPoolId":"us-east-1:one","IdentityPoolName":"one","IdentityPoolTags":{"env":"test"}}"#,
        )),
        _ => Err("unexpected sweep operation".into()),
    }
}

async fn run(bytes: &[u8]) -> TestResult<SweepRead> {
    let catalog = RuntimeCatalog::from_bytes(bytes)?;
    let registry = SchemaRegistry::new(bytes, catalog.schemas().to_vec())?;
    let database = TestDatabase::create(&admin_url()?).await?;
    let store = PgStore::create(
        &DatabaseUrl::parse(database.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    let result = sweep_and_read(&catalog, &store).await;
    store.close().await;
    database.finish().await?;
    result
}

async fn sweep_and_read(catalog: &RuntimeCatalog<'_>, store: &PgStore) -> TestResult<SweepRead> {
    let server = Server::new().await?;
    let config = SweepConfig {
        region: Some("us-east-1".into()),
        max_pages: 4,
        concurrency: 1,
        account_execution_workers: 1,
        resume: false,
        endpoint: Some(server.endpoint()?),
        ca_bundle: Some(server.ca.clone()),
        slice_timeout_secs: None,
        max_rps: None,
        max_rps_milli: None,
        initial_rps: None,
        per_bucket_concurrency: None,
        idle_timeout: None,
        pool_idle_per_host: None,
        max_page_size: None,
    };
    let (summary, requests) = server
        .capture_with(
            Box::pin(async {
                Ok(inventory_sweep::run(catalog, store, config, &TestCredentials, SweepControl::default()).await?)
            }),
            respond,
        )
        .await?;
    let resources = {
        let mut snapshot = store.begin_projection_snapshot().await?;
        let value = snapshot.resources(None, 16).await?;
        snapshot.finish().await?;
        value
    };
    let kinds = resources
        .iter()
        .map(|resource| resource.key.kind.as_str().to_owned())
        .collect();
    let requests = requests
        .iter()
        .map(|request| target(request).map(str::to_owned))
        .collect::<TestResult<Vec<_>>>()?;
    Ok((summary, requests, kinds))
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_real_identity_pool_when_child_is_not_skipped_then_full_sweep_describes_each_pool() -> TestResult {
    let (summary, requests, kinds) = run(&identity_pool_catalog(None)?).await?;
    assert_eq!(requests.iter().filter(|t| *t == "DescribeIdentityPool").count(), 1);
    assert_eq!(summary.outcomes.failed, 0);
    assert!(kinds.iter().any(|kind| kind == "AWS::Cognito::IdentityPool"));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_real_identity_pool_skip_evidence_when_full_sweep_runs_then_describe_is_never_called_and_list_kind_survives() -> TestResult {
    let (summary, requests, kinds) = run(&identity_pool_catalog_with_skip()?).await?;
    assert_eq!(requests.iter().filter(|t| *t == "ListIdentityPools").count(), 1);
    assert_eq!(requests.iter().filter(|t| *t == "DescribeIdentityPool").count(), 0);
    assert_eq!(summary.outcomes.failed, 0);
    assert!(kinds.iter().any(|kind| kind == "AWS::Cognito::IdentityPool"));
    Ok(())
}

#[test]
fn given_real_identity_pool_skip_receipt_when_compiled_then_catalog_accepts_skip() -> TestResult {
    identity_pool_catalog_with_skip().map(|_| ())
}

#[test]
fn given_receipt_for_another_describe_when_compiled_then_skip_is_refused() -> TestResult {
    let ordinary = identity_pool_catalog(None)?;
    let catalog = RuntimeCatalog::from_bytes(&ordinary)?;
    let fingerprint = overlay::SkipEvidence::fingerprint(
        &catalog,
        "cognito-identity",
        "ListIdentityPools",
        "DescribeIdentityPool",
    )?;
    let evidence = overlay::SkipEvidence::new(
        "cognito-identity",
        "ListIdentityPools",
        "GetCredentialsForIdentity",
        &fingerprint,
        "receipt for a different describe",
        1,
        "2026-11-24",
    )?;
    assert!(identity_pool_catalog(Some(&evidence)).is_err());
    Ok(())
}

fn identity_pool_catalog(evidence: Option<&overlay::SkipEvidence>) -> TestResult<Vec<u8>> {
    let services = [
        ("sts", "sts", "2011-06-15", &["GetCallerIdentity"][..]),
        ("ec2", "ec2", "2016-11-15", &["DescribeRegions"][..]),
        (
            "cognito-identity",
            "cognito-identity",
            "2014-06-30",
            &["ListIdentityPools", "DescribeIdentityPool"][..],
        ),
    ];
    super::catalog::compile_services(&services, |service, operation, plan| {
        if service != "cognito-identity" || operation != "ListIdentityPools" {
            return Ok(());
        }
        if let Some(evidence) = evidence {
            let child = overlay::OperationName::new("DescribeIdentityPool")?;
            plan.skip.push(child.clone());
            plan.skip_evidence.insert(child, evidence.clone());
        }
        Ok(())
    })
}

fn identity_pool_catalog_with_skip() -> TestResult<Vec<u8>> {
    let ordinary = identity_pool_catalog(None)?;
    let catalog = RuntimeCatalog::from_bytes(&ordinary)?;
    let fingerprint = overlay::SkipEvidence::fingerprint(
        &catalog,
        "cognito-identity",
        "ListIdentityPools",
        "DescribeIdentityPool",
    )?;
    let evidence = overlay::SkipEvidence::new(
        "cognito-identity",
        "ListIdentityPools",
        "DescribeIdentityPool",
        &fingerprint,
        "ListIdentityPools.IdentityPools == DescribeIdentityPool.IdentityPoolId; modeled describe members and raw values",
        1,
        "2026-11-24",
    )?;
    identity_pool_catalog(Some(&evidence))
}

async fn identity_pool_requests(bytes: &[u8]) -> TestResult<Vec<String>> {
    let catalog = RuntimeCatalog::from_bytes(bytes)?;
    let server = Server::new().await?;
    let client = Client::new(Config {
        extra_ca_bundle: Some(server.ca.clone()),
        ..Config::default()
    })?;
    let executor = ApiExecutor::new(ExecutorConfig {
        max_attempts: 1,
        ..ExecutorConfig::default()
    })?;
    let region = RegionId::parse("us-east-1")?;
    let endpoint = server.endpoint()?;
    let (_, requests) = server
        .capture_with(
            async {
                Ok(inventory_harness::probe::run(
                    &catalog,
                    &TestCredentials,
                    &client,
                    &executor,
                    &region,
                    &endpoint,
                    &[],
                )
                .await?)
            },
            |request| match target(request)? {
                "GetCallerIdentity" => Ok((200, r#"{"Account":"123456789012"}"#)),
                "DescribeRegions" => Ok((200, r#"{"Regions":[{"RegionName":"us-east-1"}]}"#)),
                "ListIdentityPools" => Ok((200, r#"{"IdentityPools":[{"IdentityPoolId":"us-east-1:one"}]}"#)),
                "DescribeIdentityPool" => Ok((200, r#"{"IdentityPoolId":"us-east-1:one"}"#)),
                _ => Err("unexpected probe operation".into()),
            },
        )
        .await?;
    requests
        .iter()
        .map(|request| target(request).map(str::to_owned))
        .collect()
}

#[tokio::test]
async fn given_real_identity_pool_when_child_is_not_skipped_then_describe_runs_once() -> TestResult {
    let targets = identity_pool_requests(&identity_pool_catalog(None)?).await?;
    assert_eq!(targets.iter().filter(|t| *t == "ListIdentityPools").count(), 1);
    assert_eq!(targets.iter().filter(|t| *t == "DescribeIdentityPool").count(), 1);
    Ok(())
}

#[tokio::test]
async fn given_real_identity_pool_skip_evidence_when_probing_then_describe_is_never_called() -> TestResult {
    let targets = identity_pool_requests(&identity_pool_catalog_with_skip()?).await?;
    assert_eq!(targets.iter().filter(|t| *t == "ListIdentityPools").count(), 1);
    assert_eq!(targets.iter().filter(|t| *t == "DescribeIdentityPool").count(), 0);
    Ok(())
}
