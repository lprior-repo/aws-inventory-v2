use crate::{
    consumer_fixture as fixture,
    sdk_test_support::{
        CapturedRequest, ReplayResponse, SdkReplay, TestResult, invoke, value_from_record,
    },
};
use aws_credential_types::{
    Credentials,
    provider::{ProvideCredentials, SharedCredentialsProvider, future},
};
use inventory_core::{catalog::runtime::RuntimeCatalog, inventory::AccountId};
use inventory_engine::limiter::{ApiExecutor, ExecutorConfig};
use inventory_sdk_runtime::{
    Context, ContextOptions, HttpClientOptions, Region, SdkServiceError, shared_http_client,
};
use std::{
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};
use tokio::{io::AsyncReadExt, net::TcpListener};
use tokio_util::sync::CancellationToken;

const REGION: &str = "us-east-1";
const ACCOUNT: &str = "123456789012";
const THROTTLE: &[u8] = br#"{"__type":"ThrottlingException","message":"Rate exceeded"}"#;
const PAGE: &[u8] = br#"{"DeliveryStreamNames":[],"HasMoreDeliveryStreams":false}"#;

/// Yields `FIRSTKEY` on the first resolution and `SECONDKEY` afterwards, so
/// each signed attempt reveals whether the SDK re-resolved credentials.
#[derive(Debug)]
struct RotatingCredentials {
    resolutions: AtomicUsize,
}

impl ProvideCredentials for RotatingCredentials {
    fn provide_credentials<'a>(&'a self) -> future::ProvideCredentials<'a>
    where
        Self: 'a,
    {
        let access_key = match self.resolutions.fetch_add(1, Ordering::SeqCst) {
            0 => "FIRSTKEY",
            _ => "SECONDKEY",
        };
        future::ProvideCredentials::ready(Ok(Credentials::new(
            access_key,
            "fixture-secret",
            None,
            None,
            "inventory-sweep-retry-test",
        )))
    }
}

fn json_headers() -> http::HeaderMap {
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("application/x-amz-json-1.1"),
    );
    headers
}

fn throttle_with_retry_after(seconds: &'static str) -> ReplayResponse {
    let mut headers = json_headers();
    headers.insert(
        http::header::RETRY_AFTER,
        http::HeaderValue::from_static(seconds),
    );
    ReplayResponse::new(http::StatusCode::TOO_MANY_REQUESTS, headers, THROTTLE)
}

fn page() -> ReplayResponse {
    ReplayResponse::new(http::StatusCode::OK, json_headers(), PAGE)
}

fn executor(max_attempts: u32) -> TestResult<ApiExecutor> {
    Ok(ApiExecutor::new(ExecutorConfig {
        max_attempts,
        max_backoff_ms: 1,
        ..ExecutorConfig::default()
    })?)
}

async fn context_for(
    replay: &SdkReplay,
    credentials: SharedCredentialsProvider,
) -> TestResult<Context> {
    let sdk_config = aws_types::SdkConfig::builder()
        .region(Region::new(REGION))
        .credentials_provider(credentials.clone())
        .build();
    let client = shared_http_client(HttpClientOptions {
        native_roots: false,
        extra_ca_pem: Some(replay.ca_pem().as_bytes().to_vec()),
        ..HttpClientOptions::default()
    })?;
    Ok(Context::new(
        ContextOptions {
            region: Region::new(REGION),
            endpoint_url: Some(replay.endpoint().to_owned()),
            credentials_provider: credentials,
            credential_scope: "retry-test-firehose-ListDeliveryStreams".to_owned(),
            timeout: Duration::from_secs(30),
            max_body_bytes: 1_048_576,
            cancellation: CancellationToken::new(),
            statistics: None,
            http_client: Some(client),
        },
        sdk_config,
    )
    .await?)
}

/// Drives one `ListDeliveryStreams` invocation through the same executor path
/// the sweep uses, so retry, cooldown and cancellation apply to the real SDK call.
async fn list_delivery_streams(
    catalog: &RuntimeCatalog<'_>,
    context: &Context,
    executor: &ApiExecutor,
    input: inventory_core::record::Value,
) -> TestResult<Result<(), inventory_engine::limiter::ApiError>> {
    let base = inventory_core::record::Record::encode(&input)?;
    let (_, mut inputs) = super::AttemptInputs::page(&base, &[])?;
    Ok(executor
        .execute("firehose", || {
            let input = inputs.next_attempt();
            async move {
                let input = input?;
                invoke(catalog, context, "firehose", "ListDeliveryStreams", input)
                    .await
                    .map(drop)
                    .map_err(SdkServiceError::into_api_error)
            }
        })
        .await)
}

/// Build the real catalog-derived input before timing the executor. This keeps fixture
/// compilation from satisfying the Retry-After assertion while the invocation still crosses
/// the production SDK signing boundary through `invoke`.
fn firehose_catalog() -> TestResult<Vec<u8>> {
    Ok(fixture::compile("firehose", "2015-08-04", &["ListDeliveryStreams"])?.bytes)
}

fn firehose_input(catalog: &RuntimeCatalog<'_>) -> TestResult<inventory_core::record::Value> {
    let plan = catalog
        .lookup("firehose", "ListDeliveryStreams")
        .ok_or("Firehose plan absent")?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = inventory_core::inventory::Region::Regional(
        inventory_core::inventory::RegionId::parse(REGION)?,
    );
    let input = crate::input::root_bindings(plan, Some(&account), Some(&region))?;
    Ok(value_from_record(&input)?)
}

fn authorization(request: &CapturedRequest) -> TestResult<&str> {
    Ok(request
        .headers
        .get(http::header::AUTHORIZATION)
        .ok_or("authorization header absent")?
        .to_str()?)
}

#[tokio::test]
async fn given_retry_after_directive_when_retried_then_second_attempt_waits_for_server_delay()
-> TestResult {
    let mut replay = SdkReplay::new_loopback([throttle_with_retry_after("1"), page()]).await?;
    let credentials = SharedCredentialsProvider::new(Credentials::new(
        "FIXTUREKEY",
        "fixture-secret",
        None,
        None,
        "inventory-sweep-retry-test",
    ));
    let context = context_for(&replay, credentials).await?;
    let executor = executor(2)?;
    let catalog_bytes = firehose_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let input = firehose_input(&catalog)?;
    let started = Instant::now();
    tokio::time::timeout(
        Duration::from_secs(10),
        list_delivery_streams(&catalog, &context, &executor, input),
    )
    .await???;
    let elapsed = started.elapsed();
    let requests = replay.finish().await?;
    let [first, second] = requests.as_slice() else {
        return Err(format!("expected two retry requests, found {}", requests.len()).into());
    };
    assert_eq!(first.method, second.method);
    assert_eq!(first.uri, second.uri);
    assert_eq!(first.body, second.body);
    assert_eq!(
        first.headers.get(http::header::CONTENT_TYPE),
        second.headers.get(http::header::CONTENT_TYPE)
    );
    assert!(
        elapsed >= Duration::from_secs(1),
        "retry completed after {elapsed:?}, before Retry-After elapsed"
    );
    let stats = executor.stats();
    assert_eq!(
        (
            stats.attempts,
            stats.retries,
            stats.server_delays,
            stats.successes
        ),
        (2, 1, 1, 1)
    );
    Ok(())
}

#[tokio::test]
async fn given_retry_after_cooldown_when_cancelled_then_no_further_request_is_sent() -> TestResult {
    let mut replay = SdkReplay::new_loopback([throttle_with_retry_after("60")]).await?;
    let credentials = SharedCredentialsProvider::new(Credentials::new(
        "FIXTUREKEY",
        "fixture-secret",
        None,
        None,
        "inventory-sweep-retry-test",
    ));
    let context = context_for(&replay, credentials).await?;
    let executor = executor(2)?;
    let catalog_bytes = firehose_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let input = firehose_input(&catalog)?;
    let (result, ()) = tokio::time::timeout(Duration::from_secs(10), async {
        tokio::join!(
            list_delivery_streams(&catalog, &context, &executor, input),
            async {
                while executor.stats().server_delays == 0 {
                    tokio::task::yield_now().await;
                }
                executor.cancel();
            }
        )
    })
    .await?;
    assert_eq!(
        result?.err(),
        Some(inventory_engine::limiter::ApiError::Cancelled)
    );
    let requests = replay.finish().await?;
    assert_eq!(requests.len(), 1);
    let stats = executor.stats();
    assert_eq!(
        (stats.attempts, stats.server_delays, stats.cancelled),
        (1, 1, 1)
    );
    Ok(())
}

#[tokio::test]
async fn given_pre_cancelled_executor_when_executed_then_no_connection_is_opened() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}", listener.local_addr()?);
    let sdk_config = aws_types::SdkConfig::builder()
        .region(Region::new(REGION))
        .build();
    let context = Context::new(
        ContextOptions {
            region: Region::new(REGION),
            endpoint_url: Some(url),
            credentials_provider: SharedCredentialsProvider::new(Credentials::new(
                "FIXTUREKEY",
                "fixture-secret",
                None,
                None,
                "inventory-sweep-retry-test",
            )),
            credential_scope: "retry-test-firehose-ListDeliveryStreams".to_owned(),
            timeout: Duration::from_secs(30),
            max_body_bytes: 1_048_576,
            cancellation: CancellationToken::new(),
            statistics: None,
            http_client: Some(shared_http_client(HttpClientOptions {
                native_roots: false,
                ..HttpClientOptions::default()
            })?),
        },
        sdk_config,
    )
    .await?;
    let executor = executor(2)?;
    let catalog_bytes = firehose_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let input = firehose_input(&catalog)?;
    executor.cancel();
    assert_eq!(
        list_delivery_streams(&catalog, &context, &executor, input)
            .await?
            .err(),
        Some(inventory_engine::limiter::ApiError::Cancelled)
    );
    let accepted = tokio::time::timeout(Duration::from_millis(300), listener.accept()).await;
    if let Ok(Ok((mut socket, _))) = accepted {
        let mut byte = [0_u8; 1];
        tokio::time::timeout(Duration::from_millis(100), socket.read(&mut byte)).await??;
        return Err("connection opened after pre-cancelled execution".into());
    }
    let stats = executor.stats();
    assert_eq!((stats.attempts, stats.cancelled), (0, 1));
    Ok(())
}

#[tokio::test]
async fn given_503_then_success_when_credentials_rotate_then_each_attempt_is_signed_with_its_own_key()
-> TestResult {
    let mut replay = SdkReplay::new_loopback([
        ReplayResponse::new(
            http::StatusCode::SERVICE_UNAVAILABLE,
            json_headers(),
            br#"{"message":"retry"}"#.as_slice(),
        ),
        page(),
    ])
    .await?;
    let credentials = SharedCredentialsProvider::new(RotatingCredentials {
        resolutions: AtomicUsize::new(0),
    });
    let context = context_for(&replay, credentials).await?;
    let executor = executor(2)?;
    let catalog_bytes = firehose_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let input = firehose_input(&catalog)?;
    tokio::time::timeout(
        Duration::from_secs(10),
        list_delivery_streams(&catalog, &context, &executor, input),
    )
    .await???;
    let requests = replay.finish().await?;
    let [first, second] = requests.as_slice() else {
        return Err(format!("expected two SDK attempts, got {}", requests.len()).into());
    };
    assert!(authorization(first)?.contains("Credential=FIRSTKEY/"));
    assert!(authorization(second)?.contains("Credential=SECONDKEY/"));
    Ok(())
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(1024))]
    #[test]
    fn page_attempts_match_canonical_input(cursor in proptest::collection::vec(proptest::prelude::any::<u8>(),0..256), size in 1..10000_i64) {
        use inventory_core::record::{FieldId, Record, Value};
        use proptest::test_runner::TestCaseError;
        let check = || -> TestResult<()> {
            let base = crate::input::empty_record()?;
            let fields = [
                crate::input::InputField { path: Box::new([FieldId::new(1)?, FieldId::new(2)?]), value: Value::Bytes(cursor) },
                crate::input::InputField { path: Box::new([FieldId::new(3)?]), value: Value::Int(size) }
            ];
            let expected = crate::input::merge_input(&base, &fields)?;
            let (record, mut inputs) = super::AttemptInputs::page(&base, &fields)?;
            assert_eq!(record, expected);
            for _ in 0..3 {
                assert_eq!(Record::encode(&inputs.next_attempt()?)?, record);
                assert!(inputs.initial.is_none());
            }
            Ok(())
        };
        check().map_err(|error|TestCaseError::fail(error.to_string()))?;
    }
}
