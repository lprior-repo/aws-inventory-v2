#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]
#![forbid(unsafe_code)]

use std::error::Error;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use aws_smithy_runtime_api::client::http::http_client_fn;
use aws_smithy_runtime_api::client::http::{
    HttpConnector, HttpConnectorFuture, HttpConnectorSettings, SharedHttpConnector,
};
use aws_smithy_runtime_api::client::orchestrator::{HttpRequest, HttpResponse};
use aws_smithy_runtime_api::client::result::ConnectorError;
use aws_smithy_runtime_api::client::runtime_components::RuntimeComponents;
use aws_smithy_runtime_api::http::StatusCode as SmithyStatusCode;
use aws_smithy_types::body::SdkBody;
use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue, Method, Uri};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::catalog::{Catalog, Service, Target};
use inventory_core::record::{FieldId, Key, MemberExclusions, Value, ValueRef};
use inventory_engine::limiter::RetryAfter;
use inventory_sdk_runtime::{Context, ContextOptions, SdkErrorKind, SharedHttpClient};
use inventory_wire::Services;
use tokio_util::sync::CancellationToken;

type TestResult<T = ()> = Result<T, Box<dyn Error + Send + Sync>>;

#[derive(Clone)]
struct Fixture {
    status: u16,
    content_type: &'static str,
    body: Bytes,
}

struct State {
    fixture: Fixture,
    request: Option<CapturedRequest>,
}

#[derive(Debug)]
struct CapturedRequest {
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
}

#[derive(Clone)]
struct Replay {
    state: Arc<Mutex<State>>,
}

#[derive(Clone)]
struct Connector(Replay);

impl Replay {
    fn new(fixture: Fixture) -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                fixture,
                request: None,
            })),
        }
    }

    fn respond(&self, fixture: Fixture) -> TestResult {
        let mut state = self
            .state
            .lock()
            .map_err(|_| io::Error::other("wire fixture state poisoned"))?;
        state.fixture = fixture;
        state.request = None;
        Ok(())
    }

    fn take_request(&self) -> TestResult<CapturedRequest> {
        self.state
            .lock()
            .map_err(|_| io::Error::other("wire fixture state poisoned"))?
            .request
            .take()
            .ok_or_else(|| "wire transport received no request".into())
    }
}

impl std::fmt::Debug for Connector {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("WireContractConnector")
    }
}

impl HttpConnector for Connector {
    fn call(&self, request: HttpRequest) -> HttpConnectorFuture {
        let state = Arc::clone(&self.0.state);
        HttpConnectorFuture::new(async move {
            let method = request
                .method()
                .parse::<Method>()
                .map_err(|error| ConnectorError::user(Box::new(error)))?;
            let uri = request
                .uri()
                .parse::<Uri>()
                .map_err(|error| ConnectorError::user(Box::new(error)))?;
            let headers = request
                .headers()
                .iter()
                .try_fold(
                    HeaderMap::new(),
                    |mut headers, (name, value)| -> TestResult<HeaderMap> {
                        headers.append(
                            HeaderName::from_bytes(name.as_bytes())?,
                            HeaderValue::from_bytes(value.as_bytes())?,
                        );
                        Ok(headers)
                    },
                )
                .map_err(|error| ConnectorError::user(error))?;
            let body = request
                .body()
                .bytes()
                .map(Bytes::copy_from_slice)
                .ok_or_else(|| {
                    ConnectorError::user(Box::new(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "wire contract request body was not buffered",
                    )))
                })?;
            let mut state_guard = state.lock().map_err(|_| {
                ConnectorError::user(Box::new(io::Error::other("wire fixture state poisoned")))
            })?;
            state_guard.request = Some(CapturedRequest {
                method,
                uri,
                headers,
                body,
            });
            let fixture = state_guard.fixture.clone();
            drop(state_guard);
            let status = SmithyStatusCode::try_from(fixture.status)
                .map_err(|error| ConnectorError::user(Box::new(error)))?;
            let mut response = HttpResponse::new(status, SdkBody::from(fixture.body));
            response
                .headers_mut()
                .try_insert("content-type", fixture.content_type)
                .map_err(|error| ConnectorError::user(Box::new(error)))?;
            if fixture.status == 503 {
                response
                    .headers_mut()
                    .try_insert("retry-after", "2")
                    .map_err(|error| ConnectorError::user(Box::new(error)))?;
            }
            Ok(response)
        })
    }
}

fn client(replay: Replay) -> SharedHttpClient {
    http_client_fn(
        move |_settings: &HttpConnectorSettings, _components: &RuntimeComponents| {
            SharedHttpConnector::new(Connector(replay.clone()))
        },
    )
}

async fn context(replay: Replay) -> TestResult<Context> {
    let credentials = SharedCredentialsProvider::new(Credentials::new(
        "wire-contract-access-key",
        "wire-contract-secret-key",
        None,
        None,
        "wire-contract-test",
    ));
    let region = aws_types::region::Region::new("us-east-1");
    let config = aws_types::SdkConfig::builder()
        .region(region.clone())
        .credentials_provider(credentials.clone())
        .build();
    Ok(Context::new(
        ContextOptions {
            region,
            endpoint_url: None,
            credentials_provider: credentials,
            regional_call_scopes: Vec::new(),
            timeout: Duration::from_secs(2),
            max_body_bytes: 1_048_576,
            cancellation: CancellationToken::new(),
            statistics: None,
            http_client: Some(client(replay)),
        },
        config,
    )
    .await?)
}

fn catalog_bytes() -> TestResult<Vec<u8>> {
    Ok(std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"),
    )?)
}

fn member_definition(
    service: Service<'_>,
    target: Target,
    name: &str,
) -> TestResult<(FieldId, Target)> {
    let Target::Shape(index) = target else {
        return Err("expected a modeled structure".into());
    };
    service
        .shape(index)?
        .ok_or("catalog shape index was invalid")?
        .members()?
        .try_fold(None, |found, candidate| -> TestResult<_> {
            let resolved_candidate = candidate?;
            Ok(if resolved_candidate.name()? == name {
                Some((resolved_candidate.id, resolved_candidate.target))
            } else {
                found
            })
        })?
        .ok_or_else(|| format!("modeled structure has no {name} member").into())
}

fn member(service: Service<'_>, target: Target, name: &str) -> TestResult<FieldId> {
    Ok(member_definition(service, target, name)?.0)
}

fn service<'a>(catalog: Catalog<'a>, name: &str) -> TestResult<Service<'a>> {
    catalog
        .service(name)?
        .ok_or_else(|| format!("{name} is absent from compiled catalog").into())
}

fn assert_signed_request(request: &CapturedRequest, endpoint: &str) -> TestResult {
    if request.method.as_str().is_empty()
        || request.uri.host() != Some(endpoint)
        || request.headers.get(http::header::AUTHORIZATION).is_none()
    {
        return Err(format!("request was not signed for {endpoint}").into());
    }
    Ok(())
}

#[tokio::test]
async fn list_buckets_uses_the_decoded_continuation_token_for_the_next_request() -> TestResult {
    let bytes = catalog_bytes()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let wire = Services::from_runtime(&catalog)?;
    let s3 = service(catalog.catalog(), "s3")?;
    let operation = s3
        .operations()?
        .try_fold(None, |found, candidate| -> TestResult<_> {
            let resolved_candidate = candidate?;
            Ok(if resolved_candidate.name()? == "ListBuckets" {
                Some(resolved_candidate)
            } else {
                found
            })
        })?
        .ok_or("ListBuckets is missing from the compiled S3 model")?;
    let input_token = member(s3, operation.input()?, "ContinuationToken")?;
    let output_token = member(s3, operation.output()?, "ContinuationToken")?;
    let (buckets, Target::Shape(list)) = member_definition(s3, operation.output()?, "Buckets")?
    else {
        return Err("ListBuckets has no bucket list shape".into());
    };
    let bucket = s3
        .shape(list)?
        .ok_or("missing Buckets shape")?
        .element()?
        .ok_or("missing Bucket element")?;
    let name = member(s3, bucket, "Name")?;
    let fixture = Fixture {
        status: 200,
        content_type: "application/xml",
        body: Bytes::from_static(b"<ListAllMyBucketsResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Buckets/><Owner><ID>fixture-owner</ID></Owner><ContinuationToken>fixture-next-page</ContinuationToken></ListAllMyBucketsResult>"),
    };
    let replay = Replay::new(fixture);
    let context = context(replay.clone()).await?;
    let first = inventory_wire::invoke(
        &wire,
        &context.with_call_scope(
            "us-east-1",
            "https://s3.fixture.invalid",
            Default::default(),
            1_048_576,
        )?,
        inventory_wire::OperationTarget {
            service: "s3",
            operation: "ListBuckets",
            signing_name: None,
        },
        Value::Map(Default::default()),
    )
    .await?;
    let token = first
        .record
        .root()
        .get_field(output_token)?
        .ok_or("ListBuckets omitted its continuation token")?;
    let ValueRef::Text(text_token) = token else {
        return Err("ListBuckets continuation token was not text".into());
    };
    let first_request = replay.take_request()?;
    assert_signed_request(&first_request, "s3.fixture.invalid")?;
    replay.respond(Fixture {
        status: 200,
        content_type: "application/xml",
        body: Bytes::from_static(b"<ListAllMyBucketsResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Buckets><Bucket><Name>final-bucket</Name></Bucket></Buckets></ListAllMyBucketsResult>"),
    })?;
    let second = inventory_wire::invoke(
        &wire,
        &context.with_call_scope(
            "us-east-1",
            "https://s3.fixture.invalid",
            Default::default(),
            1_048_576,
        )?,
        inventory_wire::OperationTarget {
            service: "s3",
            operation: "ListBuckets",
            signing_name: None,
        },
        Value::Map([(Key::Field(input_token), Value::Text(text_token.to_owned()))].into()),
    )
    .await?;
    if second.record.root().get_field(output_token)?.is_some() {
        return Err("final ListBuckets fixture unexpectedly returned another token".into());
    }
    let Some(ValueRef::List(rows)) = second.record.root().get_field(buckets)? else {
        return Err("final ListBuckets page lost its bucket list".into());
    };
    let Some(ValueRef::Map(row)) = rows.try_iter()?.next().transpose()? else {
        return Err("final ListBuckets page lost its bucket".into());
    };
    assert_eq!(rows.count()?, 1);
    assert!(matches!(
        row.get_field(name)?,
        Some(ValueRef::Text("final-bucket"))
    ));
    let second_request = replay.take_request()?;
    assert_signed_request(&second_request, "s3.fixture.invalid")?;
    let request_data = format!(
        "{} {}",
        second_request.uri,
        String::from_utf8_lossy(&second_request.body)
    );
    if !request_data.contains("fixture-next-page") {
        return Err("second ListBuckets request omitted the decoded continuation token".into());
    }
    Ok(())
}

#[tokio::test]
async fn organizations_member_exclusion_removes_name_but_retains_account_identity() -> TestResult {
    let bytes = catalog_bytes()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let wire = Services::from_runtime(&catalog)?;
    let organizations = service(catalog.catalog(), "organizations")?;
    let operation = organizations
        .operations()?
        .try_fold(None, |found, candidate| -> TestResult<_> {
            let resolved_candidate = candidate?;
            Ok(if resolved_candidate.name()? == "ListAccounts" {
                Some(resolved_candidate)
            } else {
                found
            })
        })?
        .ok_or("ListAccounts is missing from Organizations model")?;
    let (accounts_field, accounts_target) =
        member_definition(organizations, operation.output()?, "Accounts")?;
    let Target::Shape(list_index) = accounts_target else {
        return Err("ListAccounts Accounts was not a list".into());
    };
    let list_shape = organizations
        .shape(list_index)?
        .ok_or("Accounts list shape was invalid")?;
    let Target::Shape(account_index) = list_shape
        .element()?
        .ok_or("Accounts list element was absent")?
    else {
        return Err("Accounts list element was not a modeled structure".into());
    };
    let account_shape = Target::Shape(account_index);
    let id_field = member(organizations, account_shape, "Id")?;
    let name_field = member(organizations, account_shape, "Name")?;
    let endpoint = "https://organizations.fixture.invalid";
    let fixture = Fixture {
        status: 200,
        content_type: "application/x-amz-json-1.1",
        body: Bytes::from_static(br#"{"Accounts":[{"Id":"123456789012","Arn":"arn:aws:organizations::123456789012:account/o-example/123456789012","Email":"name@example.invalid","Name":"Parity Fixture Account"}]}"#),
    };
    let replay = Replay::new(fixture);
    let context = context(replay.clone()).await?;
    let exclusions = MemberExclusions::new([name_field])?;
    let result = inventory_wire::invoke(
        &wire,
        &context.with_call_scope("us-east-1", endpoint, exclusions, 1_048_576)?,
        inventory_wire::OperationTarget {
            service: "organizations",
            operation: "ListAccounts",
            signing_name: None,
        },
        Value::Map(Default::default()),
    )
    .await?;
    let accounts = result
        .record
        .root()
        .get_field(accounts_field)?
        .ok_or("Organizations response omitted Accounts")?;
    let ValueRef::List(list_accounts) = accounts else {
        return Err("Organizations Accounts was not a list".into());
    };
    let account = list_accounts
        .try_iter()?
        .next()
        .transpose()?
        .ok_or("Organizations fixture account missing")?;
    let ValueRef::Map(map_account) = account else {
        return Err("Organizations account was not a structure".into());
    };
    if !matches!(
        map_account.get_field(id_field)?,
        Some(ValueRef::Text("123456789012"))
    ) || map_account.get_field(name_field)?.is_some()
    {
        return Err(
            "member exclusion removed identity or retained the excluded account name".into(),
        );
    }
    assert_signed_request(&replay.take_request()?, "organizations.fixture.invalid")
}

#[tokio::test]
async fn throttling_error_preserves_status_and_retry_after_metadata() -> TestResult {
    let bytes = catalog_bytes()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let wire = Services::from_runtime(&catalog)?;
    let replay = Replay::new(Fixture {
        status: 503,
        content_type: "text/xml",
        body: Bytes::from_static(
            b"<Error><Code>SlowDown</Code><Message>fixture throttled</Message><RequestId>wire-contract</RequestId></Error>",
        ),
    });
    let context = context(replay.clone()).await?;
    let error = inventory_wire::invoke(
        &wire,
        &context.with_call_scope(
            "us-east-1",
            "https://s3.fixture.invalid",
            Default::default(),
            1_048_576,
        )?,
        inventory_wire::OperationTarget {
            service: "s3",
            operation: "ListBuckets",
            signing_name: None,
        },
        Value::Map(Default::default()),
    )
    .await
    .err()
    .ok_or("wire invocation accepted a throttling response")?;
    if error.status != Some(http::StatusCode::SERVICE_UNAVAILABLE)
        || error.kind != SdkErrorKind::Throttled
        || error.retry_after != Some(RetryAfter::Delay(Duration::from_secs(2)))
        || error
            .headers
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            != Some("2")
    {
        return Err("wire error did not preserve structured Retry-After metadata".into());
    }
    assert_signed_request(&replay.take_request()?, "s3.fixture.invalid")
}

#[tokio::test]
async fn virtual_mfa_secrets_are_not_persisted_in_inventory_records() -> TestResult {
    let bytes = catalog_bytes()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let wire = Services::from_runtime(&catalog)?;
    let iam = service(catalog.catalog(), "iam")?;
    let operation = iam
        .operations()?
        .try_fold(None, |found, candidate| -> TestResult<_> {
            let resolved_candidate = candidate?;
            Ok(if resolved_candidate.name()? == "ListVirtualMFADevices" {
                Some(resolved_candidate)
            } else {
                found
            })
        })?
        .ok_or("ListVirtualMFADevices is missing from IAM model")?;
    let (devices_field, devices_target) =
        member_definition(iam, operation.output()?, "VirtualMFADevices")?;
    let Target::Shape(list_index) = devices_target else {
        return Err("VirtualMFADevices output was not a list".into());
    };
    let list = iam
        .shape(list_index)?
        .ok_or("VirtualMFADevices list shape was invalid")?;
    let Target::Shape(device_index) = list
        .element()?
        .ok_or("VirtualMFADevices list element was missing")?
    else {
        return Err("VirtualMFADevices elements were not structures".into());
    };
    let serial_field = member(iam, Target::Shape(device_index), "SerialNumber")?;
    let seed = "U0VOVElORUwtQkFTRTMyLVNFRUQtMDAwMQ==";
    let qr = "U0VOVElORUwtUVItUE5HLTAwMDI=";
    let response = format!(
        r#"<ListVirtualMFADevicesResponse xmlns="https://iam.amazonaws.com/doc/2010-05-08/"><ListVirtualMFADevicesResult><VirtualMFADevices><member><SerialNumber>arn:aws:iam::123456789012:mfa/fixture-user-a</SerialNumber><Base32StringSeed>{seed}</Base32StringSeed><QRCodePNG>{qr}</QRCodePNG></member></VirtualMFADevices><IsTruncated>false</IsTruncated></ListVirtualMFADevicesResult></ListVirtualMFADevicesResponse>"#
    );
    let replay = Replay::new(Fixture {
        status: 200,
        content_type: "text/xml",
        body: Bytes::from(response),
    });
    let context = context(replay.clone()).await?;
    let result = inventory_wire::invoke(
        &wire,
        &context.with_call_scope(
            "us-east-1",
            "https://iam.fixture.invalid",
            Default::default(),
            1_048_576,
        )?,
        inventory_wire::OperationTarget {
            service: "iam",
            operation: "ListVirtualMFADevices",
            signing_name: None,
        },
        Value::Map(Default::default()),
    )
    .await?;
    let devices = result
        .record
        .root()
        .get_field(devices_field)?
        .ok_or("IAM response omitted VirtualMFADevices")?;
    let ValueRef::List(list_devices) = devices else {
        return Err("VirtualMFADevices response was not a list".into());
    };
    let device = list_devices
        .try_iter()?
        .next()
        .transpose()?
        .ok_or("IAM fixture device was not decoded")?;
    let ValueRef::Map(map_device) = device else {
        return Err("IAM device was not a structure".into());
    };
    if !matches!(
        map_device.get_field(serial_field)?,
        Some(ValueRef::Text(
            "arn:aws:iam::123456789012:mfa/fixture-user-a"
        ))
    ) {
        return Err("IAM fixture serial number was not preserved".into());
    }
    let record = result.record.as_bytes();
    if contains(record, seed.as_bytes())
        || contains(record, qr.as_bytes())
        || contains(record, b"SENTINEL-")
    {
        return Err("virtual MFA seed or QR payload was persisted".into());
    }
    assert_signed_request(&replay.take_request()?, "iam.fixture.invalid")
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

#[tokio::test]
async fn resource_explorer_decodes_iso8601_timestamp_offsets() -> TestResult {
    let bytes = catalog_bytes()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let wire = Services::from_runtime(&catalog)?;
    let resource_explorer = service(catalog.catalog(), "resource-explorer-2")?;
    let operation = resource_explorer
        .operations()?
        .try_fold(None, |found, candidate| -> TestResult<_> {
            let resolved_candidate = candidate?;
            Ok(if resolved_candidate.name()? == "GetIndex" {
                Some(resolved_candidate)
            } else {
                found
            })
        })?
        .ok_or("GetIndex is missing from Resource Explorer model")?;
    let created_field = member(resource_explorer, operation.output()?, "CreatedAt")?;
    let updated_field = member(resource_explorer, operation.output()?, "LastUpdatedAt")?;
    let fixture = Fixture {
        status: 200,
        content_type: "application/json",
        body: Bytes::from_static(
            br#"{"Arn":"arn:aws:resource-explorer-2:us-east-1:000000000000:index/fixture","CreatedAt":"2024-01-02T03:04:05.006Z","LastUpdatedAt":"2024-01-02T04:04:06.007+01:00","State":"ACTIVE","Type":"LOCAL"}"#,
        ),
    };
    let replay = Replay::new(fixture);
    let context = context(replay.clone()).await?;
    let result = inventory_wire::invoke(
        &wire,
        &context.with_call_scope(
            "us-east-1",
            "https://resource-explorer.fixture.invalid",
            Default::default(),
            1_048_576,
        )?,
        inventory_wire::OperationTarget {
            service: "resource-explorer-2",
            operation: "GetIndex",
            signing_name: None,
        },
        Value::Map(Default::default()),
    )
    .await?;
    let created = result
        .record
        .root()
        .get_field(created_field)?
        .ok_or("GetIndex omitted CreatedAt")?;
    let updated = result
        .record
        .root()
        .get_field(updated_field)?
        .ok_or("GetIndex omitted LastUpdatedAt")?;
    let ValueRef::Time(time_created) = created else {
        return Err("GetIndex CreatedAt was not decoded as a timestamp".into());
    };
    let ValueRef::Time(time_updated) = updated else {
        return Err("GetIndex LastUpdatedAt was not decoded as a timestamp".into());
    };
    if time_created.seconds() != 1_704_164_645
        || time_created.nanoseconds() != 6_000_000
        || time_updated.seconds() != 1_704_164_646
        || time_updated.nanoseconds() != 7_000_000
    {
        return Err("Resource Explorer timestamps did not preserve their UTC instants".into());
    }
    assert_signed_request(&replay.take_request()?, "resource-explorer.fixture.invalid")
}
