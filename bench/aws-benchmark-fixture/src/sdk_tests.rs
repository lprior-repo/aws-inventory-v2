use std::{
    path::Path,
    process::Command,
    time::{Duration, SystemTime},
};

use anyhow::{Context, Result};
use aws_config::{BehaviorVersion, retry::RetryConfig, timeout::TimeoutConfig};
use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use aws_smithy_http_client::test_util::{ReplayEvent, StaticReplayClient, infallible_client_fn};
use aws_smithy_types::body::SdkBody;
use aws_types::{SdkConfig, region::Region};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use crate::{
    aws::{Aws, OperatorMode, verify_identity},
    ledger::{self, Ledger, Progress},
    lifecycle::{self, Action},
    model::{Counts, Manifest},
    service::Quotas,
};

const ID: &str = "awsi-bench-0123456789abcdef0123";
const ACCOUNT: &str = "123456789012";
const SFN: &str = "awsi-bench-0123456789abcdef0123-sfn-00000";
const LAMBDA: &str = "awsi-bench-0123456789abcdef0123-lambda-00000";
const TABLE: &str = "awsi-bench-0123456789abcdef0123-ddb-00000";
const RULE: &str = "awsi-bench-0123456789abcdef0123-rules-00000";

fn manifest(counts: Counts) -> Result<Manifest> {
    let role = format!("arn:aws:iam::{ACCOUNT}:role/fixture-execution");
    let mut plan = Manifest::new(
        ACCOUNT.into(),
        "us-east-1".into(),
        "fixture-operator".into(),
        counts,
        Some(role.clone()),
        Some(role),
    )?;
    plan.id = ID.to_owned();
    Ok(plan)
}

fn config(replay: &StaticReplayClient) -> SdkConfig {
    test_config().http_client(replay.clone()).build()
}

fn test_config() -> aws_types::sdk_config::Builder {
    SdkConfig::builder()
        .region(Region::new("us-east-1"))
        .behavior_version(BehaviorVersion::latest())
        .credentials_provider(SharedCredentialsProvider::new(Credentials::new(
            "offline-fixture",
            "offline-fixture",
            Some("offline-session".into()),
            Some(SystemTime::now() + Duration::from_secs(3600)),
            "replay",
        )))
        .retry_config(RetryConfig::disabled())
        .timeout_config(
            TimeoutConfig::builder()
                .operation_timeout(Duration::from_secs(5))
                .build(),
        )
}

fn reply(status: u16, content_type: &str, payload: impl Into<SdkBody>) -> Result<ReplayEvent> {
    let request = http::Request::builder()
        .uri("https://offline.example/")
        .body(SdkBody::empty())?;
    let response = http::Response::builder()
        .status(status)
        .header("content-type", content_type)
        .body(payload.into())?;
    Ok(ReplayEvent::new(request, response))
}

fn json_reply(payload: Value) -> Result<ReplayEvent> {
    reply(200, "application/json", serde_json::to_vec(&payload)?)
}

async fn run(replay: &StaticReplayClient, plan: &Manifest, action: Action) -> Result<()> {
    let dir = tempfile::tempdir()?;
    run_with_config(
        &config(replay),
        &dir.path().join("fixture.json"),
        plan,
        action,
    )
    .await
}

async fn run_with_config(
    sdk: &SdkConfig,
    path: &Path,
    plan: &Manifest,
    action: Action,
) -> Result<()> {
    let quotas = Quotas {
        sfn_write_rps: 1,
        sfn_write_burst: 100,
        sfn_tag_rps: 1,
        sfn_tag_burst: 100,
    };
    let ledger = Ledger::start(path, plan).await?;
    let result = lifecycle::run(
        &Aws::from_config(sdk),
        plan,
        &CancellationToken::new(),
        action,
        4,
        &quotas,
        &ledger,
    )
    .await;
    ledger.close().await?;
    result
}

fn targets(replay: &StaticReplayClient) -> Vec<String> {
    replay
        .actual_requests()
        .filter_map(|req| req.headers().get("x-amz-target").map(str::to_owned))
        .collect()
}

fn json_request(replay: &StaticReplayClient, nth: usize) -> Result<Value> {
    let req = replay
        .actual_requests()
        .nth(nth)
        .context("missing request")?;
    Ok(serde_json::from_slice(
        req.body().bytes().context("no request body")?,
    )?)
}

fn sfn_list(name: &str) -> Value {
    json!({"stateMachines":[{"name":name,"stateMachineArn":format!("arn:aws:states:us-east-1:{ACCOUNT}:stateMachine:{name}"),"type":"STANDARD","creationDate":1_700_000_000}]})
}

#[tokio::test(start_paused = true)]
async fn apply_creates_an_inert_workflow_and_checks_every_inventory_page() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 1,
        lambda: 0,
        ddb: 0,
        rules: 0,
    })?;
    let replay = StaticReplayClient::new(vec![
        json_reply(json!({"stateMachines":[]}))?,
        json_reply(
            json!({"stateMachineArn":format!("arn:aws:states:us-east-1:{ACCOUNT}:stateMachine:{SFN}"),"creationDate":1_700_000_000}),
        )?,
        json_reply(json!({"tags":[{"key":"InventoryBenchmark","value":ID}]}))?,
        json_reply(json!({"stateMachines":[],"nextToken":"page-two"}))?,
        json_reply(sfn_list(SFN))?,
    ]);
    run(&replay, &plan, Action::Apply).await?;
    assert_eq!(
        targets(&replay),
        [
            "AWSStepFunctions.ListStateMachines",
            "AWSStepFunctions.CreateStateMachine",
            "AWSStepFunctions.ListTagsForResource",
            "AWSStepFunctions.ListStateMachines",
            "AWSStepFunctions.ListStateMachines"
        ]
    );
    let create = json_request(&replay, 1)?;
    assert_eq!(create["name"], SFN);
    assert_eq!(create["type"], "STANDARD");
    assert_eq!(
        create["tags"],
        json!([{"key":"InventoryBenchmark","value":ID}])
    );
    let definition: Value = serde_json::from_str(
        create["definition"]
            .as_str()
            .context("missing state machine definition")?,
    )?;
    assert_eq!(
        definition,
        json!({"StartAt":"Done","States":{"Done":{"Type":"Succeed"}}})
    );
    assert_eq!(json_request(&replay, 4)?["nextToken"], "page-two");
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn destroy_refuses_a_workflow_again_when_its_owner_changes_before_delete() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 1,
        lambda: 0,
        ddb: 0,
        rules: 0,
    })?;
    let foreign = json!({"tags":[{"key":"InventoryBenchmark","value":"different-owner"}]});
    let replay = StaticReplayClient::new(vec![
        json_reply(sfn_list(SFN))?,
        json_reply(json!({"tags":[{"key":"InventoryBenchmark","value":ID}]}))?,
        json_reply(json!({"tags":[{"key":"InventoryBenchmark","value":ID}]}))?,
        reply(
            400,
            "application/x-amz-json-1.0",
            r#"{"__type":"ThrottlingException","message":"Rate exceeded"}"#,
        )?,
        json_reply(foreign.clone())?,
    ]);
    assert!(run(&replay, &plan, Action::Destroy).await.is_err());
    assert_eq!(
        targets(&replay),
        [
            "AWSStepFunctions.ListStateMachines",
            "AWSStepFunctions.ListTagsForResource",
            "AWSStepFunctions.ListTagsForResource",
            "AWSStepFunctions.DeleteStateMachine",
            "AWSStepFunctions.ListTagsForResource",
        ]
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn destroy_refuses_a_foreign_workflow_on_every_rerun_without_deleting_it() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 1,
        lambda: 0,
        ddb: 0,
        rules: 0,
    })?;
    let foreign = json!({"tags":[{"key":"InventoryBenchmark","value":"different-owner"}]});
    let replay = StaticReplayClient::new(vec![
        json_reply(sfn_list(SFN))?,
        json_reply(foreign.clone())?,
        json_reply(sfn_list(SFN))?,
        json_reply(foreign)?,
    ]);
    assert!(run(&replay, &plan, Action::Destroy).await.is_err());
    assert!(run(&replay, &plan, Action::Destroy).await.is_err());
    assert_eq!(
        targets(&replay),
        [
            "AWSStepFunctions.ListStateMachines",
            "AWSStepFunctions.ListTagsForResource",
            "AWSStepFunctions.ListStateMachines",
            "AWSStepFunctions.ListTagsForResource",
        ]
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn destroy_refuses_a_workflow_without_the_ownership_tag() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 1,
        lambda: 0,
        ddb: 0,
        rules: 0,
    })?;
    let replay = StaticReplayClient::new(vec![
        json_reply(sfn_list(SFN))?,
        json_reply(json!({"tags":[{"key":"InventoryBenchmark","value":"different-owner"}]}))?,
    ]);
    assert!(run(&replay, &plan, Action::Destroy).await.is_err());
    assert_eq!(
        targets(&replay),
        [
            "AWSStepFunctions.ListStateMachines",
            "AWSStepFunctions.ListTagsForResource"
        ]
    );
    assert_eq!(
        json_request(&replay, 1)?["resourceArn"],
        format!("arn:aws:states:us-east-1:{ACCOUNT}:stateMachine:{SFN}")
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn apply_retries_throttles_then_blocks_lambda_invocation() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 0,
        lambda: 1,
        ddb: 0,
        rules: 0,
    })?;
    let replay = StaticReplayClient::new(vec![
        json_reply(json!({"Functions":[]}))?,
        reply(429, "application/json", "{\"message\":\"slow down\"}")?,
        json_reply(json!({"FunctionName":LAMBDA,"State":"Pending"}))?,
        json_reply(json!({"ReservedConcurrentExecutions":0}))?,
        json_reply(json!({"Functions":[{"FunctionName":LAMBDA}]}))?,
    ]);
    run(&replay, &plan, Action::Apply).await?;
    let methods: Vec<_> = replay
        .actual_requests()
        .map(|req| req.method().to_owned())
        .collect();
    assert_eq!(methods, ["GET", "POST", "POST", "PUT", "GET"]);
    assert!(
        replay
            .actual_requests()
            .nth(3)
            .context("missing Lambda concurrency call")?
            .uri()
            .ends_with(&format!(
                "/2017-10-31/functions/arn%3Aaws%3Alambda%3Aus-east-1%3A{ACCOUNT}%3Afunction%3A{LAMBDA}/concurrency"
            ))
    );
    let create = json_request(&replay, 2)?;
    assert_eq!(create["FunctionName"], LAMBDA);
    assert_eq!(create["Tags"]["InventoryBenchmark"], ID);
    assert_eq!(create["Handler"], "index.handler");
    assert!(
        create["Code"]["ZipFile"]
            .as_str()
            .is_some_and(|zip| zip.starts_with("UEsDB"))
    );
    assert_eq!(
        json_request(&replay, 3)?,
        json!({"ReservedConcurrentExecutions":0})
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn apply_will_not_upsert_an_unowned_eventbridge_rule() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 0,
        lambda: 0,
        ddb: 0,
        rules: 1,
    })?;
    let replay = StaticReplayClient::new(vec![
        json_reply(json!({"Rules":[]}))?,
        json_reply(json!({"Tags":[]}))?,
    ]);
    assert!(run(&replay, &plan, Action::Apply).await.is_err());
    assert_eq!(
        targets(&replay),
        ["AWSEvents.ListRules", "AWSEvents.ListTagsForResource"]
    );
    assert_eq!(
        json_request(&replay, 1)?["ResourceARN"],
        format!("arn:aws:events:us-east-1:{ACCOUNT}:rule/{RULE}")
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn destroy_a_partial_table_fixture_paginates_ownership_and_checks_absence() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 0,
        lambda: 0,
        ddb: 2,
        rules: 0,
    })?;
    let replay = StaticReplayClient::new(vec![
        json_reply(json!({"TableNames":[TABLE,"unrelated-table"]}))?,
        json_reply(json!({"Tags":[{"Key":"other","Value":"tag"}],"NextToken":"next"}))?,
        json_reply(json!({"Tags":[{"Key":"InventoryBenchmark","Value":ID}]}))?,
        json_reply(json!({"Tags":[{"Key":"other","Value":"tag"}],"NextToken":"next"}))?,
        json_reply(json!({"Tags":[{"Key":"InventoryBenchmark","Value":ID}]}))?,
        json_reply(json!({"TableDescription":{"TableName":TABLE,"TableStatus":"DELETING"}}))?,
        json_reply(json!({"TableNames":["unrelated-table"]}))?,
    ]);
    run(&replay, &plan, Action::Destroy).await?;
    let operations = targets(&replay);
    assert_eq!(
        operations
            .iter()
            .filter_map(|op| op.split_once('.').map(|(_, name)| name))
            .collect::<Vec<_>>(),
        [
            "ListTables",
            "ListTagsOfResource",
            "ListTagsOfResource",
            "ListTagsOfResource",
            "ListTagsOfResource",
            "DeleteTable",
            "ListTables"
        ]
    );
    assert_eq!(json_request(&replay, 2)?["NextToken"], "next");
    assert_eq!(json_request(&replay, 5)?, json!({"TableName":TABLE}));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn destroy_rechecks_tags_when_a_listed_table_is_not_yet_active() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 0,
        lambda: 0,
        ddb: 1,
        rules: 0,
    })?;
    let replay = StaticReplayClient::new(vec![
        json_reply(json!({"TableNames":[TABLE]}))?,
        reply(
            400,
            "application/x-amz-json-1.0",
            r#"{"__type":"ResourceNotFoundException","message":"Table is not active"}"#,
        )?,
        json_reply(json!({"Tags":[{"Key":"InventoryBenchmark","Value":ID}]}))?,
        json_reply(json!({"Tags":[{"Key":"InventoryBenchmark","Value":ID}]}))?,
        json_reply(json!({"TableDescription":{"TableName":TABLE,"TableStatus":"DELETING"}}))?,
        json_reply(json!({"TableNames":[]}))?,
    ]);

    run(&replay, &plan, Action::Destroy).await?;

    assert_eq!(
        targets(&replay),
        [
            "DynamoDB_20120810.ListTables",
            "DynamoDB_20120810.ListTagsOfResource",
            "DynamoDB_20120810.ListTagsOfResource",
            "DynamoDB_20120810.ListTagsOfResource",
            "DynamoDB_20120810.DeleteTable",
            "DynamoDB_20120810.ListTables",
        ]
    );
    assert_eq!(json_request(&replay, 4)?, json!({"TableName":TABLE}));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn destroy_recovers_a_create_interrupted_before_acknowledgment() -> Result<()> {
    const PATH_ENV: &str = "AWSI_FIXTURE_CRASH_TEST_MANIFEST";
    const EXIT_BEFORE_ACK: i32 = 91;
    let plan = manifest(Counts {
        sfn: 0,
        lambda: 0,
        ddb: 1,
        rules: 0,
    })?;
    if let Some(path) = std::env::var_os(PATH_ENV) {
        let client = infallible_client_fn(|request: http::Request<SdkBody>| {
            let (status, payload) = match request
                .headers()
                .get("x-amz-target")
                .and_then(|value| value.to_str().ok())
            {
                Some("DynamoDB_20120810.ListTables") => {
                    (http::StatusCode::OK, r#"{"TableNames":[]}"#)
                }
                Some("DynamoDB_20120810.CreateTable") => {
                    let body = request
                        .body()
                        .bytes()
                        .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok());
                    assert_eq!(
                        body.as_ref()
                            .and_then(|value| value.get("TableName"))
                            .and_then(Value::as_str),
                        Some(TABLE)
                    );
                    // The request escaped the process, but no response or destructor runs here.
                    std::process::exit(EXIT_BEFORE_ACK);
                }
                _ => (
                    http::StatusCode::BAD_REQUEST,
                    r#"{"__type":"UnexpectedOperation"}"#,
                ),
            };
            let mut response = http::Response::new(SdkBody::from(payload));
            *response.status_mut() = status;
            response.headers_mut().insert(
                "content-type",
                http::HeaderValue::from_static("application/x-amz-json-1.0"),
            );
            response
        });
        let sdk = test_config().http_client(client).build();
        return run_with_config(&sdk, Path::new(&path), &plan, Action::Apply).await;
    }

    let dir = tempfile::tempdir()?;
    let path = dir.path().join("fixture.json");
    ledger::seed(&path, &plan)?;
    let child = Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "sdk_tests::destroy_recovers_a_create_interrupted_before_acknowledgment",
        ])
        .env(PATH_ENV, &path)
        .output()?;
    assert_eq!(
        child.status.code(),
        Some(EXIT_BEFORE_ACK),
        "child stdout: {}\nchild stderr: {}",
        String::from_utf8_lossy(&child.stdout),
        String::from_utf8_lossy(&child.stderr)
    );
    let expected = |state: &str| {
        [Progress {
            kind: "ddb".into(),
            state: state.into(),
            count: 1,
        }]
    };
    assert_eq!(ledger::status(&path, &plan)?, expected("applying"));

    let denied = StaticReplayClient::new(vec![
        json_reply(json!({"TableNames":[]}))?,
        reply(
            403,
            "application/x-amz-json-1.0",
            r#"{"__type":"AccessDeniedException","message":"Cannot read tags"}"#,
        )?,
    ]);
    assert!(
        run_with_config(&config(&denied), &path, &plan, Action::Destroy)
            .await
            .is_err()
    );
    assert_eq!(ledger::status(&path, &plan)?, expected("applying"));

    let replay = StaticReplayClient::new(vec![
        json_reply(json!({"TableNames":[]}))?,
        reply(
            400,
            "application/x-amz-json-1.0",
            r#"{"__type":"ResourceNotFoundException","message":"Table is not active"}"#,
        )?,
        json_reply(json!({"Tags":[{"Key":"InventoryBenchmark","Value":ID}]}))?,
        json_reply(json!({"Tags":[{"Key":"InventoryBenchmark","Value":ID}]}))?,
        json_reply(json!({"TableDescription":{"TableName":TABLE,"TableStatus":"DELETING"}}))?,
        json_reply(json!({"TableNames":[]}))?,
    ]);
    run_with_config(&config(&replay), &path, &plan, Action::Destroy).await?;
    assert_eq!(
        targets(&replay),
        [
            "DynamoDB_20120810.ListTables",
            "DynamoDB_20120810.ListTagsOfResource",
            "DynamoDB_20120810.ListTagsOfResource",
            "DynamoDB_20120810.ListTagsOfResource",
            "DynamoDB_20120810.DeleteTable",
            "DynamoDB_20120810.ListTables",
        ]
    );
    let arn = format!("arn:aws:dynamodb:us-east-1:{ACCOUNT}:table/{TABLE}");
    assert_eq!(
        json_request(&replay, 2)?
            .get("ResourceArn")
            .and_then(Value::as_str),
        Some(arn.as_str())
    );
    assert_eq!(json_request(&replay, 4)?, json!({"TableName":TABLE}));
    assert_eq!(ledger::status(&path, &plan)?, expected("absent"));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn caller_identity_refuses_an_unapproved_role_in_the_same_account() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 1,
        lambda: 0,
        ddb: 0,
        rules: 0,
    })?;
    let xml = format!(
        "<GetCallerIdentityResponse><GetCallerIdentityResult><Account>{ACCOUNT}</Account><Arn>arn:aws:sts::{ACCOUNT}:assumed-role/other/session</Arn><UserId>test</UserId></GetCallerIdentityResult></GetCallerIdentityResponse>"
    );
    let replay = StaticReplayClient::new(vec![reply(200, "text/xml", xml)?]);
    let result = verify_identity(
        &config(&replay),
        &plan,
        OperatorMode::AssumedRole,
        &CancellationToken::new(),
    )
    .await;
    assert!(
        matches!(result, Err(err) if err.to_string().contains("assumed-role/fixture-operator/"))
    );
    assert_eq!(replay.actual_requests().count(), 1);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn caller_identity_accepts_only_the_exact_root_in_smoke_mode() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 2,
        lambda: 2,
        ddb: 2,
        rules: 2,
    })?;
    let correct = format!("arn:aws:iam::{ACCOUNT}:root");
    let role = format!("arn:aws:sts::{ACCOUNT}:assumed-role/fixture-operator/session");
    let other = "000000000001";
    let other_root = format!("arn:aws:iam::{other}:root");
    let lookalike = format!("{correct}/extra");

    for (account, arn, mode, accepted) in [
        (ACCOUNT, correct.as_str(), OperatorMode::RootSmoke, true),
        (ACCOUNT, correct.as_str(), OperatorMode::AssumedRole, false),
        (ACCOUNT, role.as_str(), OperatorMode::AssumedRole, true),
        (ACCOUNT, role.as_str(), OperatorMode::RootSmoke, false),
        (other, other_root.as_str(), OperatorMode::RootSmoke, false),
        (other, correct.as_str(), OperatorMode::RootSmoke, false),
        (ACCOUNT, lookalike.as_str(), OperatorMode::RootSmoke, false),
    ] {
        let xml = format!(
            "<GetCallerIdentityResponse><GetCallerIdentityResult><Account>{account}</Account><Arn>{arn}</Arn><UserId>test</UserId></GetCallerIdentityResult></GetCallerIdentityResponse>"
        );
        let replay = StaticReplayClient::new(vec![reply(200, "text/xml", xml)?]);
        let result =
            verify_identity(&config(&replay), &plan, mode, &CancellationToken::new()).await;
        assert_eq!(result.is_ok(), accepted, "{account} {arn}: {result:?}");
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn apply_creates_an_empty_on_demand_table_with_the_fixture_tag() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 0,
        lambda: 0,
        ddb: 1,
        rules: 0,
    })?;
    let replay = StaticReplayClient::new(vec![
        json_reply(json!({"TableNames":[]}))?,
        json_reply(json!({"TableDescription":{"TableName":TABLE,"TableStatus":"CREATING"}}))?,
        json_reply(json!({"TableNames":[TABLE]}))?,
    ]);

    run(&replay, &plan, Action::Apply).await?;

    assert_eq!(
        targets(&replay),
        [
            "DynamoDB_20120810.ListTables",
            "DynamoDB_20120810.CreateTable",
            "DynamoDB_20120810.ListTables",
        ]
    );
    assert_eq!(
        json_request(&replay, 1)?,
        json!({
            "TableName": TABLE,
            "BillingMode": "PAY_PER_REQUEST",
            "KeySchema": [{"AttributeName":"id","KeyType":"HASH"}],
            "AttributeDefinitions": [{"AttributeName":"id","AttributeType":"S"}],
            "Tags": [{"Key":"InventoryBenchmark","Value":ID}]
        })
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn apply_creates_a_disabled_rule_only_after_the_exact_arn_is_missing() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 0,
        lambda: 0,
        ddb: 0,
        rules: 1,
    })?;
    let arn = format!("arn:aws:events:us-east-1:{ACCOUNT}:rule/{RULE}");
    let replay = StaticReplayClient::new(vec![
        json_reply(json!({"Rules":[]}))?,
        reply(
            400,
            "application/x-amz-json-1.1",
            r#"{"__type":"ResourceNotFoundException","message":"Rule does not exist"}"#,
        )?,
        json_reply(json!({"RuleArn":arn}))?,
        json_reply(json!({"Tags":[{"Key":"InventoryBenchmark","Value":ID}]}))?,
        json_reply(json!({"Rules":[{"Name":RULE,"Arn":arn,"State":"DISABLED"}]}))?,
    ]);

    run(&replay, &plan, Action::Apply).await?;

    assert_eq!(
        targets(&replay),
        [
            "AWSEvents.ListRules",
            "AWSEvents.ListTagsForResource",
            "AWSEvents.PutRule",
            "AWSEvents.ListTagsForResource",
            "AWSEvents.ListRules",
        ]
    );
    assert_eq!(json_request(&replay, 1)?, json!({"ResourceARN":arn}));
    assert_eq!(
        json_request(&replay, 2)?,
        json!({
            "Name": RULE,
            "State": "DISABLED",
            "EventBusName": "default",
            "EventPattern": json!({"source":[RULE]}).to_string(),
            "Tags": [{"Key":"InventoryBenchmark","Value":ID}]
        })
    );
    assert_eq!(json_request(&replay, 3)?, json!({"ResourceARN":arn}));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn destroy_deletes_an_owned_rule_without_forcing_removal() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 0,
        lambda: 0,
        ddb: 0,
        rules: 1,
    })?;
    let arn = format!("arn:aws:events:us-east-1:{ACCOUNT}:rule/{RULE}");
    let replay = StaticReplayClient::new(vec![
        json_reply(json!({"Rules":[{"Name":RULE,"Arn":arn,"State":"DISABLED"}]}))?,
        json_reply(json!({"Tags":[{"Key":"InventoryBenchmark","Value":ID}]}))?,
        json_reply(json!({"Tags":[{"Key":"InventoryBenchmark","Value":ID}]}))?,
        json_reply(json!({}))?,
        json_reply(json!({"Rules":[]}))?,
    ]);

    run(&replay, &plan, Action::Destroy).await?;

    assert_eq!(
        targets(&replay),
        [
            "AWSEvents.ListRules",
            "AWSEvents.ListTagsForResource",
            "AWSEvents.ListTagsForResource",
            "AWSEvents.DeleteRule",
            "AWSEvents.ListRules",
        ]
    );
    assert_eq!(json_request(&replay, 1)?, json!({"ResourceARN":arn}));
    assert_eq!(
        json_request(&replay, 3)?,
        json!({"Name":RULE,"EventBusName":"default"})
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn destroy_deletes_an_owned_workflow_and_waits_while_it_remains_visible() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 1,
        lambda: 0,
        ddb: 0,
        rules: 0,
    })?;
    let arn = format!("arn:aws:states:us-east-1:{ACCOUNT}:stateMachine:{SFN}");
    let replay = StaticReplayClient::new(vec![
        json_reply(sfn_list(SFN))?,
        json_reply(json!({"tags":[{"key":"InventoryBenchmark","value":ID}]}))?,
        json_reply(json!({"tags":[{"key":"InventoryBenchmark","value":ID}]}))?,
        json_reply(json!({}))?,
        json_reply(sfn_list(SFN))?,
        json_reply(json!({"stateMachines":[]}))?,
    ]);

    run(&replay, &plan, Action::Destroy).await?;

    assert_eq!(
        targets(&replay),
        [
            "AWSStepFunctions.ListStateMachines",
            "AWSStepFunctions.ListTagsForResource",
            "AWSStepFunctions.ListTagsForResource",
            "AWSStepFunctions.DeleteStateMachine",
            "AWSStepFunctions.ListStateMachines",
            "AWSStepFunctions.ListStateMachines",
        ]
    );
    assert_eq!(json_request(&replay, 1)?, json!({"resourceArn":arn}));
    assert_eq!(json_request(&replay, 3)?, json!({"stateMachineArn":arn}));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn destroy_deletes_an_owned_lambda_after_checking_the_exact_function_arn() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 0,
        lambda: 1,
        ddb: 0,
        rules: 0,
    })?;
    let replay = StaticReplayClient::new(vec![
        json_reply(json!({"Functions":[{"FunctionName":LAMBDA}]}))?,
        json_reply(json!({"Tags":{"InventoryBenchmark":ID}}))?,
        json_reply(json!({"Tags":{"InventoryBenchmark":ID}}))?,
        reply(204, "application/json", SdkBody::empty())?,
        json_reply(json!({"Functions":[]}))?,
    ]);

    run(&replay, &plan, Action::Destroy).await?;

    let requests = replay
        .actual_requests()
        .map(|req| {
            let uri = req.uri().parse::<http::Uri>()?;
            Ok((req.method().to_owned(), uri.path().to_owned()))
        })
        .collect::<Result<Vec<_>>>()?;
    let list = "/2015-03-31/functions";
    let ownership =
        format!("{list}/arn%3Aaws%3Alambda%3Aus-east-1%3A{ACCOUNT}%3Afunction%3A{LAMBDA}");
    let delete = ownership.clone();
    assert_eq!(
        requests
            .iter()
            .map(|(method, path)| (method.as_str(), path.as_str()))
            .collect::<Vec<_>>(),
        [
            ("GET", list),
            ("GET", ownership.as_str()),
            ("GET", ownership.as_str()),
            ("DELETE", delete.as_str()),
            ("GET", list),
        ]
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn connect_pins_the_verified_credentials_and_never_switches_identity() -> Result<()> {
    use aws_credential_types::provider::{ProvideCredentials, future};
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Debug)]
    struct Rotating(AtomicUsize);
    impl ProvideCredentials for Rotating {
        fn provide_credentials<'a>(&'a self) -> future::ProvideCredentials<'a>
        where
            Self: 'a,
        {
            let n = self.0.fetch_add(1, Ordering::SeqCst);
            let key = if n == 0 {
                "AKIDVERIFIED"
            } else {
                "AKIDOTHERROLE"
            };
            future::ProvideCredentials::ready(Ok(Credentials::new(
                key,
                "secret",
                Some("token".into()),
                Some(SystemTime::now() + Duration::from_secs(3600)),
                "rotating",
            )))
        }
    }

    let plan = manifest(Counts {
        sfn: 1,
        lambda: 0,
        ddb: 0,
        rules: 0,
    })?;
    let xml = format!(
        "<GetCallerIdentityResponse><GetCallerIdentityResult><Account>{ACCOUNT}</Account><Arn>arn:aws:sts::{ACCOUNT}:assumed-role/fixture-operator/session</Arn><UserId>test</UserId></GetCallerIdentityResult></GetCallerIdentityResponse>"
    );
    let replay = StaticReplayClient::new(vec![
        reply(200, "text/xml", xml)?,
        json_reply(json!({"stateMachines":[]}))?,
    ]);
    let rotating = SdkConfig::builder()
        .region(Region::new("us-east-1"))
        .behavior_version(BehaviorVersion::latest())
        .credentials_provider(SharedCredentialsProvider::new(Rotating(AtomicUsize::new(
            0,
        ))))
        .retry_config(RetryConfig::disabled())
        .http_client(replay.clone())
        .build();
    let aws = Aws::connect(
        &plan,
        "fixture",
        OperatorMode::AssumedRole,
        &CancellationToken::new(),
        async |_: &str, _: &str| Ok(rotating.clone()),
    )
    .await?;
    aws.sfn
        .list_state_machines()
        .send()
        .await
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    let keys = replay
        .actual_requests()
        .map(|req| {
            req.headers()
                .get("authorization")
                .map(str::to_owned)
                .unwrap_or_default()
        })
        .collect::<Vec<_>>();
    assert_eq!(keys.len(), 2);
    for auth in &keys {
        assert!(auth.contains("Credential=AKIDVERIFIED/"), "{auth}");
        assert!(!auth.contains("AKIDOTHERROLE"), "{auth}");
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn connect_refuses_credentials_without_a_session_token_or_expiry() -> Result<()> {
    let plan = manifest(Counts {
        sfn: 1,
        lambda: 0,
        ddb: 0,
        rules: 0,
    })?;
    for (token, expiry) in [(None, Some(1u64)), (Some("t"), None)] {
        let sdk = SdkConfig::builder()
            .region(Region::new("us-east-1"))
            .behavior_version(BehaviorVersion::latest())
            .credentials_provider(SharedCredentialsProvider::new(Credentials::new(
                "AKID",
                "secret",
                token.map(str::to_owned),
                expiry.map(|_| SystemTime::now() + Duration::from_secs(3600)),
                "static",
            )))
            .build();
        let result = Aws::connect(
            &plan,
            "fixture",
            OperatorMode::AssumedRole,
            &CancellationToken::new(),
            async |_: &str, _: &str| Ok(sdk.clone()),
        )
        .await;
        assert!(result.is_err());
    }
    Ok(())
}
