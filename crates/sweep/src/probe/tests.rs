use super::{
    ChildProbeOutcome, ChildProbeSamples, ProbeChildren, ProbeScope, call_once, probe_children,
};
use crate::{
    credentials::{CredentialSource, TestCredentials},
    execution::test_catalog,
};
use catalog_tool::overlay::{
    Binding, ContextSource, ExecutionBranch, FixedValue, Identity, ItemSelector, MemberPath,
    OperationName, OverlayClass, Scope,
};
use inventory_core::{
    catalog::runtime::{CallablePlan, RuntimeCatalog},
    inventory::{AccountId, RegionId},
};
use inventory_engine::limiter::{ApiExecutor, ExecutorConfig};
use inventory_sdk_runtime::{Context, ContextOptions, HttpClientOptions, shared_http_client};
use std::collections::BTreeMap;

#[path = "../../../harness/tests/probe/server.rs"]
mod server;

const ACCOUNT: &str = "111122223333";
const BROWSERS: &str = r#"{
    "browserSummaries": [{
        "browserId": "testBrowser-abcdefghij",
        "browserArn": "arn:aws:bedrock-agentcore:us-east-1:111122223333:browser/testBrowser-abcdefghij",
        "status": "READY",
        "createdAt": "2026-11-23T15:06:46.337384223Z",
        "lastUpdatedAt": "2026-11-23T15:06:47Z"
    }]
}"#;
const IDENTITY_RESPONSE: &str = "<GetCallerIdentityResponse><GetCallerIdentityResult><Account>111122223333</Account><Arn>arn:aws:iam::111122223333:user/test</Arn><UserId>test</UserId></GetCallerIdentityResult></GetCallerIdentityResponse>";

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[tokio::test]
async fn given_account_when_sdk_probes_list_analyses_then_request_path_contains_account()
-> TestResult {
    let bytes = compile("quicksight", "2018-04-01", "ListAnalyses")?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    crate::validate_sdk_catalog(&catalog)?;
    let plan = catalog
        .lookup("quicksight", "ListAnalyses")
        .ok_or("ListAnalyses plan absent")?;
    let server = server::Server::new().await?;
    let endpoint = server.endpoint()?;
    let credentials = TestCredentials::new("us-east-1");
    let context = test_context(&server, &credentials).await?;
    let executor = ApiExecutor::new(ExecutorConfig {
        max_attempts: 1,
        ..ExecutorConfig::default()
    })?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = RegionId::parse("us-east-1")?;
    let scope = ProbeScope {
        region: &region,
        account: Some(&account),
        endpoint_override: Some(&endpoint),
    };
    let probe = async { Ok(call_once(&catalog, &context, &executor, plan, scope).await?) };
    let (_, requests) = server
        .capture_with(probe, |request| {
            if request.starts_with("POST /accounts/111122223333/analyses ") {
                Ok((200, r#"{"AnalysisSummaryList":[]}"#))
            } else {
                Err("SDK request did not use the account path".into())
            }
        })
        .await?;
    assert_eq!(requests.len(), 1);
    assert!(
        requests
            .first()
            .is_some_and(|request| request.starts_with("POST /accounts/111122223333/analyses "))
    );
    Ok(())
}

#[tokio::test]
async fn given_sts_account_identity_when_sdk_probes_then_account_is_returned() -> TestResult {
    let (answer, requests) =
        run_probe("sts", "2011-06-15", "GetCallerIdentity", IDENTITY_RESPONSE).await?;
    assert_eq!(requests.len(), 1);
    assert_eq!(
        answer.account.as_ref().map(AccountId::as_str),
        Some(ACCOUNT)
    );
    Ok(())
}

#[tokio::test]
async fn given_browser_created_at_when_sdk_probes_then_timestamp_is_decoded() -> TestResult {
    let (answer, requests) = run_probe(
        "bedrock-agentcore-control",
        "2023-06-05",
        "ListBrowsers",
        BROWSERS,
    )
    .await?;
    assert_eq!(requests.len(), 1);
    let bytes = compile("bedrock-agentcore-control", "2023-06-05", "ListBrowsers")?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .lookup("bedrock-agentcore-control", "ListBrowsers")
        .ok_or("ListBrowsers plan absent")?;
    let rows = crate::record::item_records(&answer.page.response, plan.items())?;
    let row = rows.first().ok_or("browser summary absent")?;
    let fields = catalog_tool::smithy::Registry::parse(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/field-ids.txt"
    )))?;
    let created_at = fields.id("createdAt").ok_or("createdAt field absent")?;
    let timestamp = row
        .root()
        .get_field(created_at)?
        .ok_or("timestamp absent")?;
    assert_eq!(
        timestamp.to_value()?,
        inventory_core::record::Value::Time(inventory_core::record::Time::new(
            1_795_446_406,
            337_384_223,
        )?)
    );
    Ok(())
}

async fn test_context(
    server: &server::Server,
    credentials: &TestCredentials,
) -> TestResult<Context> {
    let http_client = shared_http_client(HttpClientOptions {
        extra_ca_pem: Some(std::fs::read(&server.ca)?),
        ..HttpClientOptions::default()
    })?;
    Ok(Context::new(ContextOptions {
        region: aws_types::region::Region::new(credentials.region().to_owned()),
        endpoint_url: None,
        credentials_provider: credentials.credentials_provider(),
        credential_scope: "inventory-sweep-probe-test".to_owned(),
        timeout: std::time::Duration::from_secs(30),
        max_body_bytes: 1_048_576,
        cancellation: tokio_util::sync::CancellationToken::new(),
        statistics: None,
        http_client: Some(http_client),
    })
    .await?)
}

async fn run_probe(
    service: &str,
    version: &str,
    operation: &'static str,
    response: &'static str,
) -> TestResult<(super::ProbeAnswer, Vec<String>)> {
    let bytes = compile(service, version, operation)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .lookup(service, operation)
        .ok_or("probe plan absent")?;
    let server = server::Server::new().await?;
    let endpoint = server.endpoint()?;
    let credentials = TestCredentials::new("us-east-1");
    let context = test_context(&server, &credentials).await?;
    let executor = ApiExecutor::new(ExecutorConfig {
        max_attempts: 1,
        ..ExecutorConfig::default()
    })?;
    let region = RegionId::parse("us-east-1")?;
    let scope = ProbeScope {
        region: &region,
        account: None,
        endpoint_override: Some(&endpoint),
    };
    let probe = async { Ok(call_once(&catalog, &context, &executor, plan, scope).await?) };
    server
        .capture_with(probe, |request| {
            if server::target(request)? == operation {
                Ok((200, response))
            } else {
                Err("probe sent an unexpected operation".into())
            }
        })
        .await
}

fn compile(service: &str, version: &str, operation: &str) -> TestResult<Vec<u8>> {
    test_catalog::compile(service, version, &[operation], None, |_, _| Ok(()))
}

fn cognito_catalog(
    operations: &[&str],
    mut customize: impl FnMut(&str, &mut catalog_tool::overlay::OperationOverlay) -> TestResult<()>,
) -> TestResult<Vec<u8>> {
    test_catalog::compile(
        "cognito-idp",
        "2016-04-18",
        operations,
        None,
        |operation, overlay| {
            match operation {
                "ListUserPools" => {
                    overlay.class = Some(OverlayClass::Enumerate);
                    overlay.scope = Some(Scope::Region);
                    overlay.items = Some(ItemSelector::parse("UserPools")?);
                    overlay.identity = Some(Identity::Key(vec![MemberPath::new("Id")?]));
                }
                "ListUserPoolClients" => {
                    overlay.class = Some(OverlayClass::Expand);
                    overlay.scope = Some(Scope::Region);
                    overlay.items = Some(ItemSelector::parse("UserPoolClients")?);
                    overlay.bind.insert(
                        MemberPath::new("UserPoolId")?,
                        Binding::From {
                            operation: OperationName::new("ListUserPools")?,
                            path: MemberPath::selected("Id")?,
                        },
                    );
                }
                _ => {}
            }
            customize(operation, overlay)
        },
    )
}

fn cognito_response(request: &str) -> TestResult<(u16, &'static str)> {
    match server::target(request)? {
        "ListUserPools" => Ok((200, r#"{"UserPools":[{"Id":"pool-1"}]}"#)),
        "ListUserPoolClients" => Ok((200, r#"{"UserPoolClients":[{"ClientId":"client-1"}]}"#)),
        "DescribeUserPool" => Ok((200, r#"{"UserPool":{"Id":"pool-second","Name":"second"}}"#)),
        "DescribeUserPoolClient" => Ok((200, r#"{"UserPoolClient":{"ClientId":"client-1"}}"#)),
        _ => Err("unexpected Cognito operation".into()),
    }
}

#[tokio::test]
async fn given_comparison_session_when_reading_root_page_then_no_child_is_sent() -> TestResult {
    let bytes = cognito_catalog(&["ListUserPools", "ListUserPoolClients"], |_, _| Ok(()))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    crate::validate_sdk_catalog(&catalog)?;
    let root = catalog
        .lookup("cognito-idp", "ListUserPools")
        .ok_or("root plan missing")?;
    let server = server::Server::new().await?;
    let endpoint = server.endpoint()?;
    let credentials = TestCredentials::new("us-east-1");
    let context = test_context(&server, &credentials).await?;
    let executor = ApiExecutor::new(ExecutorConfig {
        max_attempts: 1,
        ..ExecutorConfig::default()
    })?;
    let region = RegionId::parse("us-east-1")?;
    let session = super::ProbeSession::new(
        &catalog,
        &context,
        &executor,
        root,
        ProbeScope {
            region: &region,
            account: None,
            endpoint_override: Some(&endpoint),
        },
    )?;
    let (completed, completion) = tokio::sync::oneshot::channel();
    let bodies = [r#"{"UserPools":[{"Id":"one"},{"Id":"two"}]}"#];
    let (page, requests) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::try_join!(
            async {
                let result = session.root_page().await;
                completed.send(()).map_err(|_| "comparison server closed")?;
                Ok::<_, Box<dyn std::error::Error>>(result?)
            },
            server.serve_until(&bodies, completion)
        )
    })
    .await??;
    assert_eq!(page.items.len(), 2);
    assert_eq!(targets(&requests)?, ["ListUserPools"]);
    Ok(())
}

#[tokio::test]
async fn given_regional_or_global_parent_when_probing_regional_child_then_signing_region_follows_scope()
-> TestResult {
    for (parent_scope, expected) in [(Scope::Region, "us-west-2"), (Scope::Account, "us-east-1")] {
        let bytes = cognito_catalog(
            &["ListUserPools", "ListUserPoolClients"],
            |operation, overlay| {
                if operation == "ListUserPools" {
                    overlay.scope = Some(parent_scope);
                }
                Ok(())
            },
        )?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let (outcomes, requests) = probe_fixture(
            &catalog,
            "us-west-2",
            ChildProbeSamples::default(),
            &["ListUserPools"],
            cognito_response,
        )
        .await?;
        assert_eq!(
            targets(&requests)?,
            ["ListUserPools", "ListUserPoolClients"]
        );
        let request = requests.last().ok_or("child not sent")?;
        assert_eq!(
            server::header(request, "authorization")?
                .split("Credential=")
                .nth(1)
                .and_then(|scope| scope.split('/').nth(2)),
            Some(expected)
        );
        assert!(
            matches!(outcomes.as_slice(), [("ListUserPoolClients", ChildProbeOutcome::Called { items: 1, errors })] if errors.is_empty())
        );
    }
    Ok(())
}

#[tokio::test]
async fn given_error_in_first_branch_when_probing_child_then_later_bindable_branch_is_sent()
-> TestResult {
    let user_pool_id = MemberPath::new("UserPoolId")?;
    let first = branch(
        "bad",
        BTreeMap::from([(
            user_pool_id.clone(),
            Binding::From {
                operation: OperationName::new("ListUserPools")?,
                path: MemberPath::new("Name")?,
            },
        )]),
    );
    let mut second = branch("good", BTreeMap::new());
    second
        .fixed
        .insert(user_pool_id, FixedValue::String("chosen-branch".into()));
    let bytes = cognito_catalog(
        &["ListUserPools", "ListUserPoolClients"],
        |operation, overlay| {
            if operation == "ListUserPoolClients" {
                overlay.branches = vec![first.clone(), second.clone()];
            }
            Ok(())
        },
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (outcomes, requests) = probe_fixture(
        &catalog,
        "us-east-1",
        ChildProbeSamples::default(),
        &["ListUserPools"],
        cognito_response,
    )
    .await?;
    assert_eq!(
        targets(&requests)?,
        ["ListUserPools", "ListUserPoolClients"]
    );
    assert_eq!(
        body(requests.last().ok_or("child not sent")?)?.get("UserPoolId"),
        Some(&serde_json::json!("chosen-branch"))
    );
    assert!(
        matches!(outcomes.as_slice(), [("ListUserPoolClients", ChildProbeOutcome::Called { items: 1, errors })] if errors.is_empty())
    );
    Ok(())
}

#[tokio::test]
async fn given_second_producer_only_has_items_when_probing_alternatives_then_child_uses_its_values()
-> TestResult {
    let bytes = second_producer_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (outcomes, requests) = probe_fixture(
        &catalog,
        "us-east-1",
        ChildProbeSamples::default(),
        &["ListUserPools", "DescribeUserPool"],
        |request| match server::target(request)? {
            "ListUserPools" => Ok((200, r#"{"UserPools":[]}"#)),
            _ => cognito_response(request),
        },
    )
    .await?;
    assert_eq!(
        targets(&requests)?,
        ["ListUserPools", "DescribeUserPool", "ListUserPoolClients"]
    );
    assert_eq!(
        body(requests.last().ok_or("child not sent")?)?.get("UserPoolId"),
        Some(&serde_json::json!("pool-second"))
    );
    assert!(
        matches!(outcomes.as_slice(), [("ListUserPoolClients", ChildProbeOutcome::Called { items: 1, errors })] if errors.is_empty())
    );
    Ok(())
}

fn second_producer_catalog() -> TestResult<Vec<u8>> {
    let user_pool_id = MemberPath::new("UserPoolId")?;
    let id = MemberPath::selected("Id")?;
    cognito_catalog(
        &["ListUserPools", "DescribeUserPool", "ListUserPoolClients"],
        |operation, overlay| {
            if operation == "DescribeUserPool" {
                overlay.class = Some(OverlayClass::Enumerate);
                overlay.scope = Some(Scope::Region);
                overlay.items = Some(ItemSelector::parse("UserPool")?);
                overlay.identity = Some(Identity::Key(vec![MemberPath::new("Id")?]));
                overlay.fixed.insert(
                    user_pool_id.clone(),
                    FixedValue::String("pool-query".into()),
                );
            }
            if operation == "ListUserPoolClients" {
                overlay.bind.insert(
                    user_pool_id.clone(),
                    Binding::FromAny(vec![
                        catalog_tool::overlay::BindingAlternative {
                            operation: OperationName::new("ListUserPools")?,
                            source: ContextSource::SelectedItem,
                            path: id.clone(),
                        },
                        catalog_tool::overlay::BindingAlternative {
                            operation: OperationName::new("DescribeUserPool")?,
                            source: ContextSource::SelectedItem,
                            path: id.clone(),
                        },
                    ]),
                );
            }
            Ok(())
        },
    )
}

#[tokio::test]
async fn given_staged_operation_cycle_when_probing_children_then_reentry_terminates() -> TestResult
{
    let bytes = cycle_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let samples = ChildProbeSamples::new(64).ok_or("invalid test limit")?;
    let (outcomes, requests) = probe_fixture(
        &catalog,
        "us-east-1",
        samples,
        &["ListUserPools"],
        cognito_response,
    )
    .await?;
    assert_eq!(
        targets(&requests)?,
        [
            "ListUserPools",
            "ListUserPoolClients",
            "ListUserPoolClients"
        ]
    );
    let pool_ids = requests
        .iter()
        .skip(1)
        .map(|request| body(request).map(|body| body.get("UserPoolId").cloned()))
        .collect::<TestResult<Vec<_>>>()?;
    assert_eq!(
        pool_ids,
        [
            Some(serde_json::json!("pool-1")),
            Some(serde_json::json!("pool-1"))
        ]
    );
    assert!(
        matches!(outcomes.as_slice(), [("ListUserPoolClients", ChildProbeOutcome::Called { items: 2, errors })] if errors.is_empty())
    );
    Ok(())
}

fn cycle_catalog() -> TestResult<Vec<u8>> {
    let user_pool_id = MemberPath::new("UserPoolId")?;
    let id = MemberPath::selected("Id")?;
    cognito_catalog(
        &["ListUserPools", "ListUserPoolClients"],
        |operation, overlay| {
            if operation == "ListUserPoolClients" {
                overlay.bind.insert(
                    user_pool_id.clone(),
                    Binding::FromAny(vec![
                        catalog_tool::overlay::BindingAlternative {
                            operation: OperationName::new("ListUserPools")?,
                            source: ContextSource::SelectedItem,
                            path: id.clone(),
                        },
                        catalog_tool::overlay::BindingAlternative {
                            operation: OperationName::new("ListUserPoolClients")?,
                            source: ContextSource::Request,
                            path: user_pool_id.clone(),
                        },
                    ]),
                );
            }
            Ok(())
        },
    )
}

fn branch(discriminator: &str, bind: BTreeMap<MemberPath, Binding>) -> ExecutionBranch {
    ExecutionBranch {
        discriminator: discriminator.into(),
        scope: Scope::Region,
        request_region: None,
        bind,
        fixed: BTreeMap::new(),
        emission: None,
        row_policy: None,
    }
}

async fn probe_fixture<'a>(
    catalog: &'a RuntimeCatalog<'_>,
    root_region: &str,
    samples: ChildProbeSamples,
    roots: &[&str],
    respond: impl Fn(&str) -> TestResult<(u16, &'static str)>,
) -> TestResult<(Vec<(&'a str, ChildProbeOutcome)>, Vec<String>)> {
    crate::validate_sdk_catalog(catalog)?;
    let server = server::Server::new().await?;
    let endpoint = server.endpoint()?;
    let root_region = RegionId::parse(root_region)?;
    let home = RegionId::parse("us-east-1")?;
    let credentials = TestCredentials::new("us-east-1");
    let context = test_context(&server, &credentials).await?;
    let executor = ApiExecutor::new(ExecutorConfig::default())?;
    let scope = ProbeScope {
        region: &home,
        account: None,
        endpoint_override: Some(&endpoint),
    };
    let plans: Vec<_> = catalog.plans().iter().collect();
    let probe = async {
        let mut parents = Vec::new();
        let service = catalog
            .plans()
            .first()
            .ok_or("catalog has no plans")?
            .service_name();
        for operation in roots {
            let plan = catalog
                .lookup(service, operation)
                .ok_or("root plan missing")?;
            let answer = call_once(
                catalog,
                &context,
                &executor,
                plan,
                ProbeScope {
                    region: &root_region,
                    ..scope
                },
            )
            .await?;
            parents.push((plan, answer));
        }
        let outcomes = probe_children(
            catalog,
            &context,
            &executor,
            scope,
            ProbeChildren::new(&plans, parents, samples),
        )
        .await?;
        fixture_outcomes(catalog, outcomes)
    };
    server.capture_with(probe, respond).await
}

fn fixture_outcomes<'a>(
    catalog: &'a RuntimeCatalog<'_>,
    outcomes: Vec<(&CallablePlan<'_>, ChildProbeOutcome)>,
) -> TestResult<Vec<(&'a str, ChildProbeOutcome)>> {
    outcomes
        .into_iter()
        .map(|(plan, outcome)| {
            let operation = catalog
                .lookup(plan.service_name(), plan.operation_name())
                .ok_or("reported child missing from catalog")?
                .operation_name();
            Ok((operation, outcome))
        })
        .collect()
}

fn targets(requests: &[String]) -> TestResult<Vec<&str>> {
    requests
        .iter()
        .map(|request| server::target(request))
        .collect()
}

fn body(request: &str) -> TestResult<serde_json::Value> {
    let (_, body) = request.split_once("\r\n\r\n").ok_or("body missing")?;
    Ok(serde_json::from_str(body)?)
}
