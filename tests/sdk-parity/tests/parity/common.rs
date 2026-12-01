use std::error::Error;
use std::future::Future;
use std::thread;
use std::time::Duration;

use aws_credential_types::Credentials;
use aws_credential_types::provider::SharedCredentialsProvider;
use aws_smithy_http_client::test_util::StaticReplayClient;
use aws_types::region::Region;
use inventory_core::catalog::{Service, Target};
use inventory_core::record::FieldId;
use inventory_sdk_runtime::{Context, ContextOptions, SharedHttpClient};
use tokio_util::sync::CancellationToken;

pub(crate) type TestResult<T> = Result<T, Box<dyn Error>>;

pub(crate) fn read_sdk_parity_catalog() -> TestResult<Vec<u8>> {
    let path = std::env::var_os("SDK_PARITY_CATALOG")
        .ok_or("SDK_PARITY_CATALOG must name the exact current compiled catalog")?;
    Ok(std::fs::read(path)?)
}

pub(crate) fn assert_request_count(replay: &StaticReplayClient, expected: usize) -> TestResult<()> {
    let actual = replay.actual_requests().count();
    if actual != expected {
        return Err(format!("SDK made {actual} requests; expected {expected}").into());
    }
    replay.assert_requests_match(&[]);
    Ok(())
}

pub(crate) async fn context(endpoint: &str, replay: StaticReplayClient) -> TestResult<Context> {
    let credentials = Credentials::new(
        "sdk-parity-fixture-access-key",
        "sdk-parity-fixture-secret",
        None,
        None,
        "sdk-parity-fixture",
    );
    Ok(Context::new(ContextOptions {
        region: Region::new("us-east-1"),
        endpoint_url: Some(String::from(endpoint)),
        credentials_provider: SharedCredentialsProvider::new(credentials),
        credential_scope: String::from("sdk-parity-fixture"),
        timeout: Duration::from_secs(2),
        max_body_bytes: 1_048_576,
        cancellation: CancellationToken::new(),
        statistics: None,
        http_client: Some(SharedHttpClient::new(replay)),
    })
    .await?)
}

pub(crate) fn shape_member(
    service: Service<'_>,
    target: Target,
    member_name: &str,
) -> TestResult<FieldId> {
    Ok(shape_member_definition(service, target, member_name)?.0)
}

pub(crate) fn shape_member_definition(
    service: Service<'_>,
    target: Target,
    member_name: &str,
) -> TestResult<(FieldId, Target)> {
    let Target::Shape(index) = target else {
        return Err("operation shape unexpectedly refers to a prelude type".into());
    };
    let shape = service
        .shape(index)?
        .ok_or("operation shape index is invalid")?;
    shape
        .members()?
        .try_fold(None, |found, member| -> TestResult<_> {
            let member = member?;
            Ok(if member.name()? == member_name {
                Some((member.id, member.target))
            } else {
                found
            })
        })?
        .ok_or_else(|| format!("catalog shape has no {member_name} member").into())
}

pub(crate) fn find_operation<'a>(
    service: Service<'a>,
    name: &str,
) -> TestResult<inventory_core::catalog::Operation<'a>> {
    service
        .operations()?
        .try_fold(None, |found, operation| -> TestResult<_> {
            let operation = operation?;
            Ok(if operation.name()? == name {
                Some(operation)
            } else {
                found
            })
        })?
        .ok_or_else(|| format!("{name} is absent from production catalog").into())
}

/// Generated `invoke` futures are large in debug builds and overflow the 2 MiB
/// default test-thread stack; the body runs on a thread with an explicit stack.
const TEST_STACK_BYTES: usize = 64 * 1024 * 1024;

pub(crate) fn run_with_stack<F, Fut>(body: F) -> TestResult<()>
where
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = TestResult<()>>,
{
    let handle = thread::Builder::new().stack_size(TEST_STACK_BYTES).spawn(
        move || -> Result<(), String> {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| error.to_string())?;
            runtime.block_on(body()).map_err(|error| error.to_string())
        },
    )?;
    let outcome = handle.join().map_err(|_| "test body thread panicked")?;
    outcome.map_err(Into::into)
}
