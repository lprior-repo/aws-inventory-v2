use super::{
    Server, TestResult,
    context::Context,
    server::{header, target},
    skip_runtime::{self, Case},
    sorted_targets,
};
use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use catalog_tool::{overlay, runtime_catalog::RuntimeCatalogCompileError};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, ProjectionSnapshotRead, ProjectionStore, SchemaRegistry,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use inventory_sweep::{CredentialSource, SweepConfig, SweepControl, SweepSummary};

struct TestCredentials;

impl CredentialSource for TestCredentials {
    fn region(&self) -> &str {
        "us-east-1"
    }

    fn credentials_provider(&self) -> SharedCredentialsProvider {
        SharedCredentialsProvider::new(Credentials::new("TEST", "TEST", None, None, "probe-test"))
    }
}

type Responder = fn(&str) -> TestResult<(u16, &'static str)>;
type SweepRead = (
    SweepSummary,
    Vec<String>,
    Vec<String>,
    Vec<(String, String)>,
);

/// Sorted service-qualified JSON targets, such as `Skipruntime.DescribeThing`.
fn json_targets(requests: &[String]) -> TestResult<Vec<&str>> {
    let mut targets = requests
        .iter()
        .map(|request| header(request, "x-amz-target"))
        .collect::<TestResult<Vec<_>>>()?;
    targets.sort_unstable();
    Ok(targets)
}

fn assert_identity_pool_binding(requests: &[String]) -> TestResult {
    let describes = requests
        .iter()
        .filter(|request| {
            target(request).is_ok_and(|operation| operation == "DescribeIdentityPool")
        })
        .collect::<Vec<_>>();
    let [request] = describes.as_slice() else {
        return Err(format!("expected one DescribeIdentityPool, saw {}", describes.len()).into());
    };
    let (_, body) = request
        .split_once("\r\n\r\n")
        .ok_or("missing identity-pool request body")?;
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(body)?,
        serde_json::json!({"IdentityPoolId":"us-east-1:one"})
    );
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

fn identity_pool_respond(request: &str) -> TestResult<(u16, &'static str)> {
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

fn skip_runtime_respond(request: &str) -> TestResult<(u16, &'static str)> {
    match target(request)? {
        "GetCallerIdentity" => Ok((200, r#"{"Account":"123456789012"}"#)),
        "DescribeRegions" => Ok((200, r#"{"Regions":[{"RegionName":"us-east-1"}]}"#)),
        "ListThings" | "DescribeThing" => Ok((200, r#"{"Items":[{"Id":"one","Count":7}]}"#)),
        _ => Err("unexpected skip runtime operation".into()),
    }
}

async fn run(case: Case) -> TestResult<SweepRead> {
    run_bytes(&skip_runtime::catalog(case)?, skip_runtime_respond).await
}

async fn run_bytes(bytes: &[u8], respond: Responder) -> TestResult<SweepRead> {
    let catalog = RuntimeCatalog::from_bytes(bytes)?;
    let registry = SchemaRegistry::new(bytes, catalog.schemas().to_vec())?;
    let database = TestDatabase::create(&admin_url()?).await?;
    let store = PgStore::create(
        &DatabaseUrl::parse(database.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    let result = sweep_and_read(&catalog, &store, respond).await;
    store.close().await;
    database.finish().await?;
    result
}

async fn sweep_and_read(
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    respond: Responder,
) -> TestResult<SweepRead> {
    let server = Server::new().await?;
    let config = SweepConfig {
        region: Some("us-east-1".into()),
        max_pages: 4,
        account_execution_workers: 1,
        resume: false,
        endpoint: Some(server.endpoint()?),
        ca_bundle: Some(server.ca.clone()),
        slice_timeout_secs: None,
        idle_timeout: None,
        pool_idle_per_host: None,
        max_page_size: None,
        catalog_loaded_ms: 0,
        phase_origin: None,
    };
    let (summary, requests) = server
        .capture_with(
            async {
                Ok::<_, Box<dyn std::error::Error>>(
                    inventory_sweep::run(
                        catalog,
                        store,
                        config,
                        &TestCredentials,
                        SweepControl::default(),
                    )
                    .await?,
                )
            },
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
    let scopes = resources
        .iter()
        .map(|resource| {
            (
                resource.key.account.as_str().to_owned(),
                resource.key.region.as_str().to_owned(),
            )
        })
        .collect();
    Ok((summary, requests, kinds, scopes))
}

async fn identity_pool_requests(bytes: &[u8]) -> TestResult<Vec<String>> {
    let catalog = RuntimeCatalog::from_bytes(bytes)?;
    let server = Server::new().await?;
    let context = Context::new(&server)?;
    let (_, requests) = server
        .capture_with(
            async { Ok::<_, Box<dyn std::error::Error>>(context.report(&catalog).await?) },
            identity_pool_respond,
        )
        .await?;
    Ok(requests)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_real_identity_pool_when_child_is_not_skipped_then_full_sweep_describes_each_pool()
-> TestResult {
    let (summary, requests, kinds, scopes) =
        run_bytes(&identity_pool_catalog(None)?, identity_pool_respond).await?;
    assert_eq!(
        sorted_targets(&requests)?,
        [
            "DescribeIdentityPool",
            "DescribeRegions",
            "GetCallerIdentity",
            "ListIdentityPools",
        ]
    );
    assert_eq!(summary.outcomes.failed, 0);
    assert_eq!(kinds, ["AWS::Cognito::IdentityPool"]);
    assert_eq!(
        scopes,
        [("123456789012".to_owned(), "us-east-1".to_owned())]
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_real_identity_pool_skip_evidence_when_full_sweep_runs_then_describe_is_never_called_and_list_kind_survives()
-> TestResult {
    let (summary, requests, kinds, scopes) =
        run_bytes(&identity_pool_catalog_with_skip()?, identity_pool_respond).await?;
    assert_eq!(
        sorted_targets(&requests)?,
        ["DescribeRegions", "GetCallerIdentity", "ListIdentityPools"]
    );
    assert_eq!(summary.outcomes.failed, 0);
    assert_eq!(kinds, ["AWS::Cognito::IdentityPool"]);
    assert_eq!(
        scopes,
        [("123456789012".to_owned(), "us-east-1".to_owned())]
    );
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
    let error = identity_pool_catalog(Some(&evidence))
        .err()
        .ok_or("receipt for another describe accepted")?;
    assert!(matches!(
        error.downcast_ref::<RuntimeCatalogCompileError>(),
        Some(RuntimeCatalogCompileError::CapabilityContext { operation, .. })
            if operation == "ListIdentityPools"
    ));
    Ok(())
}

#[tokio::test]
async fn given_real_identity_pool_when_child_is_not_skipped_then_describe_runs_once() -> TestResult
{
    let requests = identity_pool_requests(&identity_pool_catalog(None)?).await?;
    assert_eq!(
        sorted_targets(&requests)?,
        [
            "DescribeIdentityPool",
            "DescribeRegions",
            "GetCallerIdentity",
            "ListIdentityPools",
        ]
    );
    assert_identity_pool_binding(&requests)?;
    Ok(())
}

#[tokio::test]
async fn given_real_identity_pool_skip_evidence_when_probing_then_describe_is_never_called()
-> TestResult {
    let requests = identity_pool_requests(&identity_pool_catalog_with_skip()?).await?;
    assert_eq!(
        sorted_targets(&requests)?,
        ["DescribeRegions", "GetCallerIdentity", "ListIdentityPools"]
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_reviewed_skip_when_full_sweep_runs_then_no_child_call_and_kind_rows_survive()
-> TestResult {
    let (ordinary, ordinary_requests, _, _) = run(Case::Ordinary).await?;
    let (skipped, skipped_requests, kinds, _) = run(Case::Skipped).await?;
    assert_eq!(
        json_targets(&ordinary_requests)?,
        [
            "Skipruntime.DescribeRegions",
            "Skipruntime.DescribeThing",
            "Skipruntime.GetCallerIdentity",
            "Skipruntime.ListThings",
        ]
    );
    assert_eq!(
        json_targets(&skipped_requests)?,
        [
            "Skipruntime.DescribeRegions",
            "Skipruntime.GetCallerIdentity",
            "Skipruntime.ListThings",
        ]
    );
    assert_eq!(
        (ordinary.metrics.api_attempts, skipped.metrics.api_attempts),
        (4, 3)
    );
    assert_eq!((ordinary.outcomes.failed, skipped.outcomes.failed), (0, 0));
    assert_eq!(kinds, ["AWS::ApiOnly::SkipThing"]);
    assert_eq!(skipped.rows, 1);
    Ok(())
}

#[tokio::test]
async fn given_reviewed_skip_when_probing_then_child_is_called_with_the_listed_identifier()
-> TestResult {
    let catalog_bytes = skip_runtime::catalog(Case::Skipped)?;
    let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let server = Server::new().await?;
    let context = Context::new(&server)?;
    let (report, requests) = server
        .capture_with(
            async { Ok::<_, Box<dyn std::error::Error>>(context.report(&catalog).await?) },
            skip_runtime_respond,
        )
        .await?;
    assert_eq!(
        json_targets(&requests)?,
        [
            "Skipruntime.DescribeRegions",
            "Skipruntime.DescribeThing",
            "Skipruntime.GetCallerIdentity",
            "Skipruntime.ListThings",
        ]
    );
    let describes = requests
        .iter()
        .filter(|request| {
            matches!(
                header(request, "x-amz-target"),
                Ok("Skipruntime.DescribeThing")
            )
        })
        .collect::<Vec<_>>();
    let [request] = describes.as_slice() else {
        return Err(format!("expected one DescribeThing, saw {}", describes.len()).into());
    };
    let (_, body) = request
        .split_once("\r\n\r\n")
        .ok_or("missing request body")?;
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(body)?,
        serde_json::json!({"Id":"one"})
    );
    let expected = "skipruntime DescribeThing awsJson1_1 items 1";
    assert!(report.lines().any(|line| line == expected), "{report}");
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_parent_additional_emission_when_different_kind_child_is_skipped_then_both_kinds_are_stored()
-> TestResult {
    let (summary, requests, mut kinds, _) = run(Case::AdditionalEmission).await?;
    assert_eq!(
        json_targets(&requests)?,
        [
            "Skipruntime.DescribeRegions",
            "Skipruntime.GetCallerIdentity",
            "Skipruntime.ListThings",
        ]
    );
    kinds.sort();
    assert_eq!(
        kinds,
        ["AWS::ApiOnly::SkipChild", "AWS::ApiOnly::SkipThing"]
    );
    assert_eq!(summary.rows, 2);
    assert_eq!(summary.outcomes.failed, 0);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_same_named_child_in_another_service_when_parent_skips_local_child_then_remote_child_still_runs()
-> TestResult {
    let (summary, requests, mut kinds, _) = run(Case::CrossService).await?;
    assert_eq!(
        json_targets(&requests)?,
        [
            "Otherskip.DescribeThing",
            "Skipruntime.DescribeRegions",
            "Skipruntime.GetCallerIdentity",
            "Skipruntime.ListThings",
        ]
    );
    assert_eq!(summary.metrics.api_attempts, 4);
    kinds.sort();
    assert_eq!(
        kinds,
        ["AWS::ApiOnly::SkipChild", "AWS::ApiOnly::SkipThing"]
    );
    Ok(())
}
