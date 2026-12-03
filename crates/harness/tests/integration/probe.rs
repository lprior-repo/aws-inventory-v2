#[path = "probe/catalog.rs"]
mod catalog;
#[path = "probe/children.rs"]
mod children;
#[path = "probe/cli.rs"]
mod cli;
#[path = "probe/comparison.rs"]
mod comparison;
#[path = "probe/context.rs"]
mod context;
#[path = "probe/context_report.rs"]
mod context_report;
#[path = "probe/outcome.rs"]
mod outcome;
#[path = "probe/pair.rs"]
mod pair;
#[path = "probe/proof.rs"]
mod proof;
#[path = "probe/responses.rs"]
mod responses;
#[path = "probe/rest.rs"]
mod rest;
#[path = "probe/scoped.rs"]
mod scoped;
#[path = "probe/server.rs"]
mod server;
#[path = "probe/service_catalogs.rs"]
mod service_catalogs;
#[path = "../../../catalog-tool/tests/support/service_fixture.rs"]
mod service_fixture;
#[path = "probe/service_model.rs"]
mod service_model;
#[path = "probe/skip_execution.rs"]
mod skip_execution;
#[path = "../../../catalog-tool/tests/support/skip_runtime.rs"]
mod skip_runtime;
#[path = "probe/skip_validation.rs"]
mod skip_validation;

use inventory_core::catalog::runtime::RuntimeCatalog;
use server::{Server, TestResult};

const PROTOCOL_TOTAL: &str =
    "protocol awsJson1_1 items 1 empty 1 unsupported 1 failed 1 skipped-child 0";

fn sorted_targets(requests: &[String]) -> TestResult<Vec<&str>> {
    let mut targets = requests
        .iter()
        .map(|request| server::target(request))
        .collect::<TestResult<Vec<_>>>()?;
    targets.sort_unstable();
    Ok(targets)
}

fn assert_outcome_report(report: &str) -> TestResult {
    let mut rows = report.lines();
    for prefix in [
        "cognito-identity-provider ListIdentityProviders awsJson1_1 failed decode shape=ListIdentityProvidersResponse ",
        "cognito-identity-provider ListResourceServers awsJson1_1 unsupported ",
    ] {
        let row = rows.next().ok_or("outcome report omitted a failure row")?;
        let detail = row
            .strip_prefix(prefix)
            .ok_or("outcome report failure row changed order or classification")?;
        assert!(!detail.is_empty());
    }
    assert_eq!(
        rows.next(),
        Some("cognito-identity-provider ListUserPoolClients awsJson1_1 empty")
    );
    assert_eq!(
        rows.next(),
        Some("cognito-identity-provider ListUserPools awsJson1_1 items 2")
    );
    assert_eq!(
        rows.collect::<Vec<_>>(),
        [
            "total items 1",
            "total empty 1",
            "total unsupported 1",
            "total failed 1",
            "total skipped-child 0",
            PROTOCOL_TOTAL,
        ]
    );
    Ok(())
}

#[tokio::test]
async fn given_four_outcomes_when_probed_twice_then_rows_and_totals_are_stable() -> TestResult {
    let bytes = service_catalogs::cognito_outcomes_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (report, requests) = proof::twice(&catalog).await?;
    assert_outcome_report(&report)?;
    assert_eq!(
        sorted_targets(&requests)?,
        [
            "ListIdentityProviders",
            "ListIdentityProviders",
            "ListResourceServers",
            "ListResourceServers",
            "ListUserPoolClients",
            "ListUserPoolClients",
            "ListUserPools",
            "ListUserPools",
        ]
    );
    Ok(())
}

#[tokio::test]
async fn given_next_token_when_calling_once_then_only_first_page_returns() -> TestResult {
    let bytes = catalog::cognito_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (answer, requests) = proof::once(&catalog).await?;
    assert_eq!(answer.http_version, Some(http::Version::HTTP_11));
    assert_eq!(
        requests
            .iter()
            .map(|request| server::target(request))
            .collect::<TestResult<Vec<_>>>()?,
        ["ListUserPools"]
    );
    Ok(())
}

#[tokio::test]
async fn given_child_plan_when_calling_once_then_root_contract_rejects_before_transport()
-> TestResult {
    let bytes = catalog::cognito_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let server = Server::new().await?;
    let context = context::Context::new(&server)?;
    let result = context
        .once(
            &catalog,
            "cognito-identity-provider",
            "ListUserPoolClients",
            None,
        )
        .await?;
    assert!(matches!(
        result,
        Err(inventory_sweep::SweepError::InvalidConfig(
            "probe requires a root callable from this catalog"
        ))
    ));
    Ok(())
}

#[tokio::test]
async fn given_no_python_when_probe_cli_runs_then_report_contains_every_enumeration() -> TestResult
{
    let bytes = service_catalogs::cognito_outcomes_catalog()?;
    let (report, requests) = cli::run(&bytes, &[], outcome::outcome_response).await?;
    assert_eq!(
        sorted_targets(&requests)?,
        [
            "ListIdentityProviders",
            "ListResourceServers",
            "ListUserPoolClients",
            "ListUserPools",
        ]
    );
    assert_outcome_report(&report)?;
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn given_report_symlink_to_future_receipt_when_comparing_then_neither_is_written()
-> TestResult {
    let bytes = catalog::apprunner_compare_catalog()?;
    let work = tempfile::tempdir()?;
    let report = work.path().join("probe.report");
    let receipt = work.path().join("probe.report.skip.toml");
    std::os::unix::fs::symlink(&receipt, &report)?;
    tokio::fs::write(work.path().join("probe.catalog"), bytes).await?;
    let server = Server::new().await?;
    let mut command = cli::command(&server, work.path())?;
    command.args([
        "--compare-pair",
        "apprunner/ListVpcConnectors/DescribeVpcConnector",
        "--compared-at",
        "2026-11-24T00:00:00Z",
    ]);
    let bodies = [
        "<GetCallerIdentityResponse><GetCallerIdentityResult><Account>123456789012</Account></GetCallerIdentityResult></GetCallerIdentityResponse>",
        r#"{"VpcConnectors":[{"VpcConnectorArn":"arn-fixture"}]}"#,
        r#"{"VpcConnector":{"VpcConnectorArn":"arn-fixture"}}"#,
    ];
    let (completed, completion) = tokio::sync::oneshot::channel();
    let (output, _) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::try_join!(
            async {
                let output = command.output().await?;
                completed.send(()).map_err(|_| "comparison server closed")?;
                Ok::<_, Box<dyn std::error::Error>>(output)
            },
            server.serve_until(&bodies, completion)
        )
    })
    .await??;
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(!receipt.try_exists()?);
    assert_eq!(std::fs::read_link(&report)?, receipt);
    Ok(())
}
