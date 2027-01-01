use super::*;
use crate::execution::page::{
    child::{
        Context,
        policy_dfgk_tests::{project_children, projected_references},
    },
    consumer_index::ConsumerIndex,
};
use crate::test_store;
use inventory_core::inventory::{DiscoveryContext, OperationId, ScopeKey, ServiceId};
use inventory_engine::inventory::{
    PageCommit, PgStore, SchemaRegistry, SweepId, WorkLease, WorkSpec,
};
use inventory_harness::postgres::TestDatabase;
use sqlx::PgPool;

pub(super) struct Scenario {
    pub database: TestDatabase,
    pub store: PgStore,
    pub sweep: SweepId,
    pub account: AccountId,
    pub home: RegionId,
    last_request: std::sync::Mutex<Option<crate::sdk_test_support::CapturedRequest>>,
}

impl Scenario {
    pub async fn new(catalog: &RuntimeCatalog<'_>, name: &str) -> TestResult<Self> {
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let (database, store) = test_store::create(registry).await?;
        Ok(Self {
            database,
            store,
            sweep: SweepId::new(name.to_owned())?,
            account: AccountId::parse("123456789012")?,
            home: RegionId::parse("us-east-1")?,
            last_request: std::sync::Mutex::new(None),
        })
    }

    pub async fn reopen(self) -> TestResult<Self> {
        let Self {
            database,
            store,
            sweep,
            account,
            home,
            last_request,
        } = self;
        store.close().await;
        let resolved_store = test_store::open(&database).await?;
        Ok(Self {
            database,
            store: resolved_store,
            sweep,
            account,
            home,
            last_request,
        })
    }

    pub async fn finish(self) -> TestResult {
        self.store.close().await;
        self.database.finish().await?;
        Ok(())
    }

    pub async fn seed(&self, plan: &CallablePlan<'_>) -> TestResult {
        let region = if plan.scope() == PlanScope::Account {
            Region::Global
        } else {
            Region::Regional(self.home.clone())
        };
        let scope = ScopeKey::new(
            self.account.clone(),
            region.clone(),
            ServiceId::parse(plan.service_name())?,
            OperationId::parse(plan.operation_name())?,
            None,
        )?;
        let input = input::root_bindings(plan, Some(&self.account), Some(&region))?;
        self.store
            .seed_works(&[WorkSpec::new(
                self.sweep.clone(),
                scope,
                None,
                input.into_bytes(),
            )?])
            .await?;
        Ok(())
    }

    pub async fn claim(&self, operation: &str) -> TestResult<WorkLease> {
        let lease = self
            .store
            .claim(&self.sweep, 1000, 10000)
            .await?
            .ok_or("expected durable work absent")?;
        assert_eq!(
            lease.scope().operation().as_str(),
            operation,
            "unexpected operation scheduled"
        );
        Ok(lease)
    }

    pub fn request(&self, plan: &CallablePlan<'_>, lease: &WorkLease) -> TestResult<Record> {
        let base = Record::from_bytes(lease.bindings().to_vec())?;
        let cursor = cursor::Cursor::decode(lease.token())?;
        let mut fields = cursor.request_fields(plan.pagination())?;
        if let Some(size) = plan.pagination().page_size.as_ref() {
            fields.push(input::InputField {
                path: size.path.clone(),
                value: Value::Int(i64::from(size.max)),
            });
        }
        Ok(input::merge_input(&base, &fields)?)
    }

    pub fn last_request(&self) -> TestResult<crate::sdk_test_support::CapturedRequest> {
        self.last_request
            .lock()
            .map_err(|error| std::io::Error::other(error.to_string()))?
            .clone()
            .ok_or_else(|| "SDK request capture absent".into())
    }

    pub async fn apply(
        &self,
        catalog: &RuntimeCatalog<'_>,
        plan: &CallablePlan<'_>,
        lease: WorkLease,
        request: &Record,
        body: &[u8],
    ) -> TestResult<crate::sdk_test_support::CapturedRequest> {
        let region = routing::request_region(
            plan,
            lease.scope().region(),
            &self.home,
            lease.scope().branch(),
        )?;
        let endpoint = routing::resolve(plan, &region)?;
        let (sdk_page, wire) = crate::sdk_test_support::invoke_replay_result(
            &catalog,
            plan,
            &endpoint.signing_region,
            request,
            body.to_vec(),
        )
        .await?;
        *self
            .last_request
            .lock()
            .map_err(|error| std::io::Error::other(error.to_string()))? = Some(wire.clone());
        let captured = self.last_request()?;
        assert_eq!(captured, wire);
        verify_request(plan, &endpoint.signing_region, &captured)?;
        let response = sdk_page?.record;
        let branch = routing::execution_branch(plan, lease.scope().branch())?;
        for row in item_records(&response, plan.items())? {
            if !crate::row_policy::selected(plan, branch, &row, request, &response)? {
                return Err("row policy filtered a row from a filter-free IoT/IAM plan".into());
            }
        }
        let next = cursor::Cursor::decode(lease.token())?.next(
            plan.pagination(),
            &response,
            &http::HeaderMap::new(),
            10,
        )?;
        let ancestry = DiscoveryContext::decode(lease.context())?;
        let consumers = ConsumerIndex::build(catalog)?;
        let context = Context::new(plan, &self.sweep, &self.account, &self.home, &consumers);
        let (observations, children) = project_children(
            catalog,
            &context,
            lease.scope(),
            request,
            &response,
            &ancestry,
        )?;
        let unresolved = projected_references(
            catalog,
            &context,
            lease.scope(),
            request,
            &response,
            &observations,
        )?;
        let done = next.is_none();
        let (next_token, continuation_digest) = next.map_or((None, None), |advance| {
            (
                Some(advance.cursor.into_bytes()),
                advance.continuation_digest,
            )
        });
        self.store
            .commit_page(PageCommit {
                lease,
                observations,
                unresolved,
                children,
                tags: Vec::new(),
                edges: Vec::new(),
                next_token,
                continuation_digest,
                done,
                observed_at_ms: 1001,
            })
            .await?;
        Ok(wire)
    }

    pub async fn reader(&self) -> TestResult<PgPool> {
        test_store::reader(&self.database).await
    }

    pub async fn assert_nodes(
        &self,
        kind: &str,
        expected: usize,
    ) -> TestResult<Vec<(String, String, String)>> {
        let reader = self.reader().await?;
        let nodes: Vec<(String, String, String)> =
            sqlx::query_as("SELECT account,region,id FROM resources WHERE kind=$1 ORDER BY id")
                .bind(kind)
                .fetch_all(&reader)
                .await?;
        assert_eq!(nodes.len(), expected, "wrong durable node count for {kind}");
        for (account, region, id) in &nodes {
            assert_eq!(account, "123456789012");
            let key = inventory_core::inventory::ResourceKey {
                account: AccountId::parse(account)?,
                region: Region::parse(region)?,
                kind: inventory_core::inventory::Kind::parse(kind)?,
                id: inventory_core::inventory::ResourceId::parse(id)?,
            };
            assert!(
                crate::test_store::projection_resource(&self.store, &key)
                    .await?
                    .is_some(),
                "graph projection resource missing"
            );
        }
        reader.close().await;
        Ok(nodes)
    }
}

pub(super) fn xml(operation: &str, result: &str) -> Vec<u8> {
    format!("<{operation}Response xmlns=\"https://iam.amazonaws.com/doc/2010-05-08/\"><{operation}Result>{result}</{operation}Result></{operation}Response>").into_bytes()
}
fn verify_request(
    plan: &CallablePlan<'_>,
    region: &str,
    wire: &crate::sdk_test_support::CapturedRequest,
) -> TestResult {
    use inventory_core::catalog::runtime::RuntimeProtocol;

    let expected_method = match plan.protocol() {
        RuntimeProtocol::AwsQuery => http::Method::POST,
        RuntimeProtocol::AwsJson10 | RuntimeProtocol::AwsJson11 => http::Method::POST,
        RuntimeProtocol::RestJson1 if plan.operation_name() == "ListAuditSuppressions" => {
            http::Method::POST
        }
        RuntimeProtocol::RestJson1 if plan.service_name() == "iot" => http::Method::GET,
        RuntimeProtocol::RestJson1 => http::Method::POST,
        RuntimeProtocol::RpcV2Cbor | RuntimeProtocol::Ec2Query | RuntimeProtocol::RestXml => {
            return Err("unreviewed IoT/IAM request protocol".into());
        }
    };
    assert_eq!(wire.method, expected_method);
    if expected_method == http::Method::GET {
        assert!(!wire.uri.path().is_empty());
        assert!(wire.body.is_empty());
    } else {
        assert_eq!(wire.uri.path(), path_for_operation(plan.operation_name()));
        assert_eq!(wire.uri.query(), None);
    }
    let content_type = match plan.protocol() {
        RuntimeProtocol::AwsQuery => "application/x-www-form-urlencoded",
        RuntimeProtocol::AwsJson10 => "application/x-amz-json-1.0",
        RuntimeProtocol::AwsJson11 => "application/x-amz-json-1.1",
        RuntimeProtocol::RestJson1 => "application/json",
        RuntimeProtocol::RpcV2Cbor | RuntimeProtocol::Ec2Query | RuntimeProtocol::RestXml => {
            return Err("unreviewed IoT/IAM request protocol".into());
        }
    };
    if expected_method != http::Method::GET {
        assert_eq!(
            wire.headers
                .get(http::header::CONTENT_TYPE)
                .ok_or("SDK request omitted content-type")?
                .to_str()?,
            content_type
        );
    }
    let target = wire
        .headers
        .get("x-amz-target")
        .map(http::HeaderValue::to_str)
        .transpose()?;
    match plan.protocol() {
        RuntimeProtocol::AwsQuery => {
            assert_eq!(target, None);
            request_contains(wire, &format!("Action={}", plan.operation_name()))?;
        }
        RuntimeProtocol::AwsJson10 | RuntimeProtocol::AwsJson11 => {
            assert_eq!(
                target,
                Some(
                    format!(
                        "{}.{}",
                        if plan.service_name() == "kms" {
                            "TrentService"
                        } else {
                            plan.service_name()
                        },
                        plan.operation_name()
                    )
                    .as_str()
                )
            );
            let _: Json = serde_json::from_slice(&wire.body)?;
        }
        RuntimeProtocol::RestJson1 => {
            assert_eq!(target, None);
            if expected_method != http::Method::GET {
                let _: Json = serde_json::from_slice(&wire.body)?;
            }
        }
        RuntimeProtocol::RpcV2Cbor | RuntimeProtocol::Ec2Query | RuntimeProtocol::RestXml => {
            return Err("unreviewed IoT/IAM request protocol".into());
        }
    }
    assert_sigv4_scope(plan, region, wire)?;
    Ok(())
}

fn path_for_operation(operation: &str) -> &'static str {
    match operation {
        "ListAuditSuppressions" => "/audit/suppressions/list",
        _ => "/",
    }
}

fn assert_sigv4_scope(
    plan: &CallablePlan<'_>,
    region: &str,
    wire: &crate::sdk_test_support::CapturedRequest,
) -> TestResult {
    let authorization = wire
        .headers
        .get(http::header::AUTHORIZATION)
        .ok_or("SDK request omitted SigV4 authorization")?
        .to_str()?;
    let credential = authorization
        .split("Credential=")
        .nth(1)
        .and_then(|value| value.split(',').next())
        .ok_or("SigV4 credential scope absent")?;
    let signing_name = if plan.service_name() == "iam" {
        "iam"
    } else {
        plan.service_name()
    };
    let suffix = format!("/{region}/{signing_name}/aws4_request");
    assert!(
        credential.starts_with("FIXTUREKEY/") && credential.ends_with(&suffix),
        "unexpected SigV4 credential scope: {credential}"
    );
    Ok(())
}

pub(super) fn request_contains(
    wire: &crate::sdk_test_support::CapturedRequest,
    expected: &str,
) -> TestResult {
    let body = std::str::from_utf8(&wire.body)?;
    assert!(
        wire.uri.to_string().contains(expected) || body.contains(expected),
        "request did not contain {expected}: {body}"
    );
    Ok(())
}
