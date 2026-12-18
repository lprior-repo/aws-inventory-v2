use std::error::Error;
use std::time::Duration;

use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use aws_types::region::Region;
use inventory_core::record::{FieldId, MemberExclusions};
use tokio_util::sync::CancellationToken;

use super::{Context, ContextOptions};
use std::fmt::Debug;
use std::sync::Arc;

type TestResult = Result<(), Box<dyn Error>>;

fn ensure(condition: bool, message: &str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(std::io::Error::other(message.to_owned()).into())
    }
}

fn ensure_eq<T: Debug + PartialEq>(actual: T, expected: T, message: &str) -> TestResult {
    if actual == expected {
        Ok(())
    } else {
        Err(
            std::io::Error::other(format!("{message}: expected {expected:?}, got {actual:?}"))
                .into(),
        )
    }
}

fn options(
    credentials_provider: SharedCredentialsProvider,
    max_body_bytes: usize,
) -> Result<ContextOptions, inventory_engine::limiter::ApiError> {
    Ok(ContextOptions {
        region: Region::new("us-east-1"),
        endpoint_url: None,
        credentials_provider,
        regional_call_scopes: Vec::new(),
        timeout: Duration::from_secs(5),
        max_body_bytes,
        cancellation: CancellationToken::new(),
        statistics: None,
        http_client: Some(crate::transport::shared_http_client(
            crate::transport::HttpClientOptions::default(),
        )?),
    })
}

fn credentials(access_key: &'static str) -> SharedCredentialsProvider {
    SharedCredentialsProvider::new(Credentials::new(
        access_key,
        "secret",
        None,
        None,
        "sdk-runtime-test",
    ))
}
async fn create_context(
    options: ContextOptions,
) -> Result<Context, inventory_engine::limiter::ApiError> {
    let config = aws_types::SdkConfig::builder()
        .region(options.region.clone())
        .credentials_provider(options.credentials_provider.clone())
        .build();
    Context::new(options, config).await
}

#[tokio::test]
async fn cold_call_scopes_reuse_regional_config_and_endpoint() -> TestResult {
    let context = create_context(options(credentials("fixture"), 64)?).await?;
    for n in [1, 16, 256, 4376, 10000] {
        for i in 0..n {
            let url = format!("https://service-{i}.example");
            let call = || {
                context.with_call_scope(
                    Region::new("us-east-1"),
                    &url,
                    MemberExclusions::default(),
                    64,
                )
            };
            let first = call()?;
            let second = call()?;
            ensure(Arc::ptr_eq(&first.region, &second.region), "shared region")?;
            ensure(
                Arc::ptr_eq(
                    first.scoped_endpoint_url.as_ref().ok_or("missing url")?,
                    second.scoped_endpoint_url.as_ref().ok_or("missing url")?,
                ),
                "shared endpoint",
            )?;
        }
        let configs = context.shared.scoped_configs.lock().map_err(|_| "lock")?;
        ensure_eq(configs.regions.len(), 1, "region count")?;
        ensure_eq(
            configs.endpoints.len(),
            usize::try_from(n)?,
            "endpoint count",
        )?;
    }
    Ok(())
}

#[tokio::test]
async fn repeated_scoped_context_reuses_configured_transport() -> TestResult {
    let options = options(credentials("scoped-cache"), 64)?;
    let config = aws_types::SdkConfig::builder()
        .region(options.region.clone())
        .credentials_provider(options.credentials_provider.clone())
        .use_fips(true)
        .use_dual_stack(true)
        .build();
    let context = Context::new(options, config).await?;
    let endpoint = "https://service.example";
    let first = context.with_call_scope(
        Region::new("us-west-2"),
        endpoint,
        MemberExclusions::default(),
        32,
    )?;
    let second = context.with_call_scope(
        Region::new("us-west-2"),
        endpoint,
        MemberExclusions::default(),
        32,
    )?;
    let exclusions = MemberExclusions::new([FieldId::new(7)?])?;
    let excluded = context.with_call_scope(Region::new("us-west-2"), endpoint, exclusions, 32)?;
    let other_endpoint = context.with_call_scope(
        Region::new("us-west-2"),
        "https://other.example",
        MemberExclusions::default(),
        32,
    )?;
    let other_limit = context.with_call_scope(
        Region::new("us-west-2"),
        endpoint,
        MemberExclusions::default(),
        16,
    )?;
    let other_region =
        context.with_call_scope(Region::new("us-east-1"), endpoint, exclusions, 32)?;
    let reordered = context.with_call_scope(Region::new("us-west-2"), endpoint, exclusions, 32)?;
    ensure(
        std::ptr::eq(reordered.sdk_config(), first.sdk_config()),
        "scope with different exclusions did not reuse transport config",
    )?;
    ensure(
        !std::ptr::eq(other_region.sdk_config(), first.sdk_config()),
        "transport config was incorrectly shared across regions",
    )?;
    ensure(
        std::ptr::eq(other_endpoint.sdk_config(), first.sdk_config()),
        "regional transport config was duplicated for another endpoint",
    )?;
    ensure_eq(
        reordered.endpoint_url(),
        first.endpoint_url(),
        "reused endpoint",
    )?;
    ensure_eq(
        other_region.sdk_config().region().map(Region::as_ref),
        Some("us-east-1"),
        "regional transport config",
    )?;
    ensure_eq(
        first.sdk_config().region().map(Region::as_ref),
        Some("us-west-2"),
        "original transport config",
    )?;

#[tokio::test]
async fn regional_call_scope_selects_the_bound_issuer_credentials_and_endpoint() -> TestResult {
    let home_provider = credentials("home-issuer");
    let regional_provider = credentials("regional-issuer");
    let mut options = options(home_provider.clone(), 64)?;
    options.regional_call_scopes.push(crate::RegionalCallScope {
        region: "us-west-2".to_owned(),
        endpoint_url: "https://127.0.0.1:19002".to_owned(),
        credentials_provider: regional_provider.clone(),
    });
    let config = aws_types::SdkConfig::builder()
        .region(options.region.clone())
        .credentials_provider(home_provider)
        .build();
    let context = Context::new(options, config).await?;
    let scoped = context.with_call_scope(
        Region::new("us-west-2"),
        "https://modeled.example",
        MemberExclusions::default(),
        64,
    )?;
    ensure_eq(
        scoped.endpoint_url(),
        Some("https://127.0.0.1:19002"),
        "regional endpoint",
    )?;
    let credentials = scoped
        .sdk_config()
        .credentials_provider()
        .ok_or("regional credentials provider missing")?
        .provide_credentials()
        .await?;
    ensure_eq(credentials.access_key_id(), "regional-issuer", "regional issuer")?;
    let home = context.with_call_scope(
        Region::new("us-east-1"),
        "https://home.example",
        MemberExclusions::default(),
        64,
    )?;
    let credentials = home
        .sdk_config()
        .credentials_provider()
        .ok_or("home credentials provider missing")?
        .provide_credentials()
        .await?;
    ensure_eq(credentials.access_key_id(), "home-issuer", "home issuer")?;
    Ok(())
}

#[tokio::test]
async fn repeated_scoped_context_reuses_configured_transport() -> TestResult {
    let options = options(credentials("scoped-cache"), 64)?;
    let config = aws_types::SdkConfig::builder()
        .region(options.region.clone())
        .credentials_provider(options.credentials_provider.clone())
        .use_fips(true)
        .use_dual_stack(true)
        .build();
    let context = Context::new(options, config).await?;
    let endpoint = "https://service.example";
    let first = context.with_call_scope(
        Region::new("us-west-2"),
        endpoint,
        MemberExclusions::default(),
        32,
    )?;
    let second = context.with_call_scope(
        Region::new("us-west-2"),
        endpoint,
        MemberExclusions::default(),
        32,
    )?;
    let exclusions = MemberExclusions::new([FieldId::new(7)?])?;
    let excluded = context.with_call_scope(Region::new("us-west-2"), endpoint, exclusions, 32)?;
    let other_endpoint = context.with_call_scope(
        Region::new("us-west-2"),
        "https://other.example",
        MemberExclusions::default(),
        32,
    )?;
    let other_limit = context.with_call_scope(
        Region::new("us-west-2"),
        endpoint,
        MemberExclusions::default(),
        16,
    )?;
    let other_region =
        context.with_call_scope(Region::new("us-east-1"), endpoint, exclusions, 32)?;
    let reordered = context.with_call_scope(Region::new("us-west-2"), endpoint, exclusions, 32)?;
    ensure(
        std::ptr::eq(reordered.sdk_config(), first.sdk_config()),
        "scope with different exclusions did not reuse transport config",
    )?;
    ensure(
        !std::ptr::eq(other_region.sdk_config(), first.sdk_config()),
        "transport config was incorrectly shared across regions",
    )?;
    ensure(
        std::ptr::eq(other_endpoint.sdk_config(), first.sdk_config()),
        "regional transport config was duplicated for another endpoint",
    )?;
    ensure_eq(reordered.endpoint_url(), first.endpoint_url(), "reused endpoint")?;
    ensure_eq(
        other_region.sdk_config().region().map(Region::as_ref),
        Some("us-east-1"),
        "regional transport config",
    )?;
    ensure_eq(
        first.sdk_config().region().map(Region::as_ref),
        Some("us-west-2"),
        "original transport config",
    )?;
    ensure_eq(
        other_endpoint.endpoint_url(),
        Some("https://other.example"),
        "other endpoint",
    )?;
    ensure_eq(other_limit.max_body_bytes(), 16, "other body limit")?;
    ensure_eq(first.endpoint_url(), Some(endpoint), "scoped endpoint")?;
    ensure_eq(first.max_body_bytes(), 32, "scoped body limit")?;
    ensure_eq(second.max_body_bytes(), 32, "reused body limit")?;
    ensure_eq(
        first.sdk_config().use_fips(),
        Some(false),
        "catalog FIPS mode",
    )?;
    ensure_eq(
        first.sdk_config().use_dual_stack(),
        Some(false),
        "catalog dual-stack mode",
    )?;
    ensure_eq(
        context
            .shared
            .scoped_configs
            .lock()
            .map_err(|_| std::io::Error::other("scoped cache poisoned"))?
            .regions
            .values()
            .map(std::collections::HashMap::len)
            .sum::<usize>(),
        3,
        "distinct regional transport configs",
    )?;
    Ok(())
}
