use std::{
    collections::BTreeMap,
    ops::Bound::{Excluded, Unbounded},
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, bail, ensure};
use aws_config::{BehaviorVersion, retry::RetryConfig};
use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use aws_smithy_http_client::test_util::infallible_client_fn;
use aws_smithy_types::body::SdkBody;
use aws_types::{SdkConfig, region::Region};
use clap::Parser;
use http::{Method, Request, Response, StatusCode};
use serde_json::{Value, json};

use crate::{Cli, dispatch, ledger, model::Manifest};

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const OPERATOR: &str = "fixture-operator";
const OUTSIDE: &str = "unrelated-resource";

#[tokio::test(start_paused = true)]
async fn mixed_9000_resources_apply_and_destroy_offline() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("manifest.json");
    let file = path.to_str().context("manifest path must be UTF-8")?;
    let cloud = Arc::new(Mutex::new(Cloud::new()));
    let load = async |region: &str, profile: &str| {
        ensure!(
            region == REGION && profile == "offline",
            "unexpected SDK configuration"
        );
        Ok(sdk_config(region, Arc::clone(&cloud)))
    };
    let plan = Cli::try_parse_from([
        "fixture",
        "plan",
        file,
        "--account",
        ACCOUNT,
        "--region",
        REGION,
        "--operator-role",
        OPERATOR,
        "--sfn-role",
        "arn:aws:iam::123456789012:role/sfn",
        "--lambda-role",
        "arn:aws:iam::123456789012:role/lambda",
        "--sfn",
        "4000",
        "--lambda",
        "4500",
        "--ddb",
        "400",
        "--rules",
        "100",
    ])?;
    dispatch(plan.command, &load).await?;
    let before = std::fs::read(&path)?;
    let manifest: Manifest = serde_json::from_slice(&before)?;
    let id = &manifest.id;
    check_ledger(&path, &manifest, "planned")?;
    assert_eq!(
        snapshot(&cloud, None)?,
        0,
        "planning must not send SDK requests"
    );

    let apply = Cli::try_parse_from(["fixture", "apply", file, "--profile", "offline"])?;
    dispatch(apply.command, &load).await?;
    check_ledger(&path, &manifest, "present")?;
    let applied = snapshot(&cloud, Some(id))?;
    println!(
        "offline apply: verified all 9,000 exact names and ownership tags ({applied} SDK requests)"
    );

    let destroy = Cli::try_parse_from(["fixture", "destroy", file, "--profile", "offline"])?;
    dispatch(destroy.command, &load).await?;
    check_ledger(&path, &manifest, "absent")?;
    let destroyed = snapshot(&cloud, None)?
        .checked_sub(applied)
        .context("request count regressed")?;
    let identity_checks = cloud
        .lock()
        .map_err(|_| anyhow::anyhow!("simulator lock poisoned"))?
        .identity_checks;
    assert_eq!(
        identity_checks, 2,
        "verify STS identity separately for apply and destroy"
    );
    assert_eq!(
        std::fs::read(&path)?,
        before,
        "preserve the manifest through both commands"
    );
    println!(
        "offline destroy: no fixture resources remain; four unrelated resources preserved ({destroyed} SDK requests)"
    );
    Ok(())
}

fn check_ledger(path: &std::path::Path, manifest: &Manifest, state: &str) -> Result<()> {
    let rows = ledger::status(path, manifest)?;
    let counts = rows
        .into_iter()
        .map(|row| (row.kind, row.state, row.count))
        .collect::<Vec<_>>();
    let expected = [
        ("ddb", 400),
        ("lambda", 4_500),
        ("rules", 100),
        ("sfn", 4_000),
    ]
    .map(|(kind, count)| (kind.to_owned(), state.to_owned(), count));
    assert_eq!(counts, expected);
    Ok(())
}

fn sdk_config(region: &str, cloud: Arc<Mutex<Cloud>>) -> SdkConfig {
    // The connector has no socket or fallback, even for unexpected requests.
    let client = infallible_client_fn(move |request| {
        let response = cloud
            .lock()
            .map_err(|_| anyhow::anyhow!("simulator lock poisoned"))
            .and_then(|mut cloud| cloud.handle(&request));
        match response {
            Ok(response) => response,
            Err(error) => json_response(
                StatusCode::BAD_REQUEST,
                json!({
                    "__type": "OfflineContractViolation",
                    "message": format!("{} {}: {error:#}", request.method(), request.uri()),
                }),
            ),
        }
    });
    SdkConfig::builder()
        .region(Region::new(region.to_owned()))
        .behavior_version(BehaviorVersion::latest())
        .credentials_provider(SharedCredentialsProvider::new(Credentials::new(
            "offline-fixture",
            "offline-fixture",
            Some("offline-session".into()),
            Some(std::time::SystemTime::now() + std::time::Duration::from_secs(3600)),
            "simulator",
        )))
        .retry_config(RetryConfig::disabled())
        .http_client(client)
        .build()
}

fn snapshot(cloud: &Mutex<Cloud>, fixture: Option<&str>) -> Result<usize> {
    let cloud = cloud
        .lock()
        .map_err(|_| anyhow::anyhow!("simulator lock poisoned"))?;
    for (store, label, count) in [
        (&cloud.sfn, "sfn", 4_000usize),
        (&cloud.lambda, "lambda", 4_500),
        (&cloud.ddb, "ddb", 400),
        (&cloud.rules, "rules", 100),
    ] {
        assert_eq!(
            store.0.get(OUTSIDE),
            Some(&Resource::unrelated()),
            "{label} must preserve the non-fixture resource"
        );
        let resources = store.0.iter().filter(|(name, _)| name.as_str() != OUTSIDE);
        if let Some(id) = fixture {
            assert_eq!(resources.clone().count(), count, "{label} resource count");
            for (index, (name, resource)) in resources.enumerate() {
                assert_eq!(*name, format!("{id}-{label}-{index:05}"));
                assert_eq!(resource.owner, id, "ownership tag of {name}");
                if label == "lambda" {
                    assert_eq!(
                        resource.reserved_concurrency,
                        Some(0),
                        "{name} must not be invokable"
                    );
                }
                if label == "rules" {
                    assert_eq!(
                        resource.inspected_at,
                        Some(1),
                        "apply must verify the ownership tag after creating {name}"
                    );
                }
            }
        } else {
            assert_eq!(resources.count(), 0, "{label} fixture resources remaining");
        }
    }
    Ok(cloud.requests)
}

struct Cloud {
    sfn: Store,
    lambda: Store,
    ddb: Store,
    rules: Store,
    requests: usize,
    identity_checks: usize,
}

impl Cloud {
    fn new() -> Self {
        Self {
            sfn: Store::new(),
            lambda: Store::new(),
            ddb: Store::new(),
            rules: Store::new(),
            requests: 0,
            identity_checks: 0,
        }
    }

    fn handle(&mut self, request: &Request<SdkBody>) -> Result<Response<SdkBody>> {
        self.requests = self.requests.saturating_add(1);
        match request.uri().host() {
            Some("sts.us-east-1.amazonaws.com") => self.identity(request),
            host => {
                ensure!(
                    self.identity_checks > 0,
                    "resource requests must start with STS identity verification"
                );
                let check = self.identity_checks;
                let body = match host {
                    Some("lambda.us-east-1.amazonaws.com") => return self.lambda(request, check),
                    Some("states.us-east-1.amazonaws.com") => {
                        self.sfn(target(request)?, &request_json(request)?, check)?
                    }
                    // ARN-addressed DynamoDB operations can use the account endpoint.
                    Some(
                        "dynamodb.us-east-1.amazonaws.com"
                        | "123456789012.ddb.us-east-1.amazonaws.com",
                    ) => self.ddb(target(request)?, &request_json(request)?, check)?,
                    Some("events.us-east-1.amazonaws.com") => {
                        return self.rules(target(request)?, &request_json(request)?, check);
                    }
                    _ => bail!("unsupported service endpoint"),
                };
                Ok(json_response(StatusCode::OK, body))
            }
        }
    }

    fn identity(&mut self, request: &Request<SdkBody>) -> Result<Response<SdkBody>> {
        let form = std::str::from_utf8(request.body().bytes().context("no STS request body")?)?;
        ensure!(
            request.method() == Method::POST
                && form
                    .split('&')
                    .any(|param| param == "Action=GetCallerIdentity"),
            "unexpected STS operation"
        );
        self.identity_checks = self.identity_checks.saturating_add(1);
        Ok(response(
            StatusCode::OK,
            "text/xml",
            SdkBody::from(format!(
                "<GetCallerIdentityResponse><GetCallerIdentityResult><Account>{ACCOUNT}</Account><Arn>arn:aws:sts::{ACCOUNT}:assumed-role/{OPERATOR}/offline</Arn><UserId>offline</UserId></GetCallerIdentityResult></GetCallerIdentityResponse>"
            )),
        ))
    }

    fn sfn(&mut self, target: &str, body: &Value, check: usize) -> Result<Value> {
        let arn_prefix = "arn:aws:states:us-east-1:123456789012:stateMachine:";
        match target {
            "AWSStepFunctions.ListStateMachines" => Ok(self.sfn.page(
                body["nextToken"].as_str(), None, 1_000, "stateMachines", "nextToken", |name| {
                    json!({"name":name,"stateMachineArn":format!("{arn_prefix}{name}"),"type":"STANDARD","creationDate":1_700_000_000})
                },
            )),
            "AWSStepFunctions.CreateStateMachine" => {
                let name = field(body, "name")?;
                self.sfn.create(name, tag(body, "tags", "key", "value")?)?;
                Ok(json!({"stateMachineArn":format!("{arn_prefix}{name}"),"creationDate":1_700_000_000}))
            }
            "AWSStepFunctions.ListTagsForResource" => {
                let name = strip(field(body, "resourceArn")?, arn_prefix)?;
                let owner = self.sfn.inspect(name, check).context("workflow not found")?;
                Ok(json!({"tags":[{"key":"InventoryBenchmark","value":owner}]}))
            }
            "AWSStepFunctions.DeleteStateMachine" => {
                self.sfn.delete(strip(field(body, "stateMachineArn")?, arn_prefix)?, check)?;
                Ok(json!({}))
            }
            _ => bail!("unsupported operation {target}"),
        }
    }

    fn ddb(&mut self, target: &str, body: &Value, check: usize) -> Result<Value> {
        match target {
            "DynamoDB_20120810.ListTables" => Ok(self.ddb.page(
                body["ExclusiveStartTableName"].as_str(),
                None,
                100,
                "TableNames",
                "LastEvaluatedTableName",
                |name| json!(name),
            )),
            "DynamoDB_20120810.CreateTable" => {
                let name = field(body, "TableName")?;
                self.ddb.create(name, tag(body, "Tags", "Key", "Value")?)?;
                Ok(json!({"TableDescription":{"TableName":name,"TableStatus":"CREATING"}}))
            }
            "DynamoDB_20120810.ListTagsOfResource" => {
                let name = strip(
                    field(body, "ResourceArn")?,
                    "arn:aws:dynamodb:us-east-1:123456789012:table/",
                )?;
                let owner = self.ddb.inspect(name, check).context("table not found")?;
                Ok(json!({"Tags":[{"Key":"InventoryBenchmark","Value":owner}]}))
            }
            "DynamoDB_20120810.DeleteTable" => {
                let name = field(body, "TableName")?;
                self.ddb.delete(name, check)?;
                Ok(json!({"TableDescription":{"TableName":name,"TableStatus":"DELETING"}}))
            }
            _ => bail!("unsupported operation {target}"),
        }
    }

    fn rules(&mut self, target: &str, body: &Value, check: usize) -> Result<Response<SdkBody>> {
        let arn_prefix = "arn:aws:events:us-east-1:123456789012:rule/";
        let result = match target {
            "AWSEvents.ListRules" => self.rules.page(
                body["NextToken"].as_str(),
                body["NamePrefix"].as_str(),
                40,
                "Rules",
                "NextToken",
                |name| json!({"Name":name,"Arn":format!("{arn_prefix}{name}")}),
            ),
            "AWSEvents.ListTagsForResource" => {
                let name = strip(field(body, "ResourceARN")?, arn_prefix)?;
                let Some(owner) = self.rules.inspect(name, check) else {
                    return Ok(json_response(
                        StatusCode::BAD_REQUEST,
                        json!({
                            "__type":"ResourceNotFoundException", "message":"Rule does not exist",
                        }),
                    ));
                };
                json!({"Tags":[{"Key":"InventoryBenchmark","Value":owner}]})
            }
            "AWSEvents.PutRule" => {
                let name = field(body, "Name")?;
                ensure!(
                    body["EventBusName"] == "default",
                    "rule {name} must target the default bus"
                );
                ensure!(body["State"] == "DISABLED", "rule {name} must be disabled");
                self.rules
                    .create(name, tag(body, "Tags", "Key", "Value")?)?;
                json!({"RuleArn":format!("{arn_prefix}{name}")})
            }
            "AWSEvents.DeleteRule" => {
                ensure!(
                    body["EventBusName"] == "default",
                    "rule delete must target the default bus"
                );
                self.rules.delete(field(body, "Name")?, check)?;
                json!({})
            }
            _ => bail!("unsupported operation {target}"),
        };
        Ok(json_response(StatusCode::OK, result))
    }

    fn lambda(&mut self, request: &Request<SdkBody>, check: usize) -> Result<Response<SdkBody>> {
        let list = "/2015-03-31/functions";
        let path = request.uri().path();
        let result = match (request.method(), path == list) {
            (&Method::GET, true) => {
                let marker = request.uri().query().and_then(|query| {
                    query
                        .split('&')
                        .find_map(|param| param.strip_prefix("Marker="))
                });
                self.lambda.page(
                    marker,
                    None,
                    50,
                    "Functions",
                    "NextMarker",
                    |name| json!({"FunctionName":name}),
                )
            }
            (&Method::POST, true) => {
                let body = request_json(request)?;
                let name = field(&body, "FunctionName")?;
                self.lambda
                    .create(name, field(&body["Tags"], "InventoryBenchmark")?)?;
                json!({"FunctionName":name,"State":"Pending"})
            }
            (&Method::GET, false) => {
                let name = strip(
                    path,
                    "/2015-03-31/functions/arn%3Aaws%3Alambda%3Aus-east-1%3A123456789012%3Afunction%3A",
                )?;
                let owner = self
                    .lambda
                    .inspect(name, check)
                    .context("function not found")?;
                json!({"Tags":{"InventoryBenchmark":owner}})
            }
            (&Method::PUT, false) => {
                let name = lambda_name(path, "/2017-10-31/functions/")?
                    .strip_suffix("/concurrency")
                    .context("invalid concurrency path")?;
                let body = request_json(request)?;
                ensure!(
                    body["ReservedConcurrentExecutions"] == 0,
                    "function {name} must not be invokable"
                );
                self.lambda
                    .0
                    .get_mut(name)
                    .context("function not found")?
                    .reserved_concurrency = Some(0);
                json!({"ReservedConcurrentExecutions":0})
            }
            (&Method::DELETE, false) => {
                self.lambda
                    .delete(lambda_name(path, "/2015-03-31/functions/")?, check)?;
                return Ok(response(
                    StatusCode::NO_CONTENT,
                    "application/json",
                    SdkBody::empty(),
                ));
            }
            _ => bail!("unsupported Lambda operation"),
        };
        Ok(json_response(StatusCode::OK, result))
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Resource {
    owner: String,
    inspected_at: Option<usize>,
    reserved_concurrency: Option<u32>,
}

impl Resource {
    fn unrelated() -> Self {
        Self {
            owner: "another-owner".into(),
            inspected_at: None,
            reserved_concurrency: None,
        }
    }
}

struct Store(BTreeMap<String, Resource>);

impl Store {
    fn new() -> Self {
        Self(BTreeMap::from([(OUTSIDE.into(), Resource::unrelated())]))
    }

    fn create(&mut self, name: &str, owner: &str) -> Result<()> {
        use std::collections::btree_map::Entry;
        match self.0.entry(name.to_owned()) {
            Entry::Occupied(_) => bail!("duplicate create of {name}"),
            Entry::Vacant(entry) => {
                entry.insert(Resource {
                    owner: owner.to_owned(),
                    inspected_at: None,
                    reserved_concurrency: None,
                });
                Ok(())
            }
        }
    }

    fn inspect(&mut self, name: &str, check: usize) -> Option<&str> {
        self.0.get_mut(name).map(|record| {
            record.inspected_at = Some(check);
            record.owner.as_str()
        })
    }

    fn delete(&mut self, name: &str, check: usize) -> Result<()> {
        let record = self
            .0
            .get(name)
            .with_context(|| format!("missing resource {name}"))?;
        ensure!(
            record.inspected_at == Some(check),
            "delete of {name} without a fresh ownership check"
        );
        self.0
            .remove(name)
            .context("losing resource during delete")?;
        Ok(())
    }

    fn page(
        &self,
        after: Option<&str>,
        prefix: Option<&str>,
        limit: usize,
        items: &str,
        continuation: &str,
        row: impl Fn(&str) -> Value,
    ) -> Value {
        let mut names = self
            .0
            .range::<str, _>((after.map_or(Unbounded, Excluded), Unbounded))
            .map(|(name, _)| name.as_str())
            .filter(|name| prefix.is_none_or(|prefix| name.starts_with(prefix)));
        let page = names.by_ref().take(limit).collect::<Vec<_>>();
        let mut reply = json!({(items):page.iter().copied().map(row).collect::<Vec<_>>()});
        if names.next().is_some()
            && let Some(last) = page.last()
        {
            reply[continuation] = json!(last);
        }
        reply
    }
}

fn target(request: &Request<SdkBody>) -> Result<&str> {
    Ok(request
        .headers()
        .get("x-amz-target")
        .context("missing x-amz-target")?
        .to_str()?)
}

fn request_json(request: &Request<SdkBody>) -> Result<Value> {
    Ok(serde_json::from_slice(
        request.body().bytes().context("missing SDK request body")?,
    )?)
}

fn field<'a>(body: &'a Value, key: &str) -> Result<&'a str> {
    body[key]
        .as_str()
        .with_context(|| format!("missing string field {key}"))
}

fn tag<'a>(body: &'a Value, tags: &str, key: &str, value: &str) -> Result<&'a str> {
    body[tags]
        .as_array()
        .and_then(|tags| tags.iter().find(|tag| tag[key] == "InventoryBenchmark"))
        .and_then(|tag| tag[value].as_str())
        .context("missing InventoryBenchmark tag")
}

fn lambda_name<'a>(path: &'a str, base: &str) -> Result<&'a str> {
    strip(
        strip(path, base)?,
        "arn%3Aaws%3Alambda%3Aus-east-1%3A123456789012%3Afunction%3A",
    )
}

fn strip<'a>(value: &'a str, prefix: &str) -> Result<&'a str> {
    value
        .strip_prefix(prefix)
        .with_context(|| format!("{value} must begin with {prefix}"))
}

fn json_response(status: StatusCode, body: Value) -> Response<SdkBody> {
    response(status, "application/json", SdkBody::from(body.to_string()))
}

fn response(status: StatusCode, content_type: &'static str, body: SdkBody) -> Response<SdkBody> {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response.headers_mut().insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static(content_type),
    );
    response
}
