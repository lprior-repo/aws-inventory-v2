use std::error::Error;
use std::time::Duration;

use aws_credential_types::{
    Credentials,
    provider::{ProvideCredentials, SharedCredentialsProvider},
};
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

#[tokio::test]
async fn regional_call_scope_selects_the_bound_issuer_credentials_and_endpoint() -> TestResult {
    let home_provider = credentials("home-issuer");
    let first_regional_provider = credentials("regional-issuer");
    let second_regional_provider = credentials("different-regional-issuer");
    let mut options = options(home_provider.clone(), 64)?;
    options.regional_call_scopes.push(crate::RegionalCallScope {
        region: "us-west-2".to_owned(),
        endpoint_url: "https://127.0.0.1:19002".to_owned(),
        credentials_provider: first_regional_provider.clone(),
    });
    options.regional_call_scopes.push(crate::RegionalCallScope {
        region: "us-east-1".to_owned(),
        endpoint_url: "https://home.example".to_owned(),
        credentials_provider: home_provider.clone(),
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
    ensure_eq(
        scoped
            .credentials_provider()
            .provide_credentials()
            .await?
            .access_key_id(),
        "regional-issuer",
        "regional signer provider",
    )?;
    let western = context.with_call_scope(
        "us-west-2",
        "https://ignored.example",
        MemberExclusions::default(),
        64,
    )?;
    ensure_eq(
        western
            .sdk_config()
            .credentials_provider()
            .ok_or("scoped config has no issuer")?
            .provide_credentials()
            .await?
            .access_key_id(),
        "regional-issuer",
        "regional transport signer provider",
    )?;
    ensure(
        context
            .with_required_call_scope(
                "us-west-2",
                "https://127.0.0.1:19004",
                MemberExclusions::default(),
                64,
            )
            .is_err(),
        "regional call scope rejects an endpoint different from its bound endpoint",
    )?;
    ensure(
        context
            .with_call_scope_and_credentials(
                "us-west-2",
                "https://127.0.0.1:19004",
                MemberExclusions::default(),
                64,
                credentials("wrong-endpoint"),
            )
            .is_err(),
        "regional call scope rejects a custom provider paired with another region endpoint",
    )?;
    let alternate = context.with_call_scope_and_credentials(
        "us-west-2",
        "https://127.0.0.1:19002",
        MemberExclusions::default(),
        64,
        second_regional_provider,
    )?;
    ensure_eq(
        alternate
            .credentials_provider()
            .provide_credentials()
            .await?
            .access_key_id(),
        "different-regional-issuer",
        "alternate regional signer provider",
    )?;
    let home = context.with_call_scope(
        Region::new("us-east-1"),
        "https://home.example",
        MemberExclusions::default(),
        64,
    )?;
    ensure_eq(
        home.credentials_provider()
            .provide_credentials()
            .await?
            .access_key_id(),
        "home-issuer",
        "home signer provider",
    )?;
    ensure(
        context
            .with_call_scope(
                "ap-southeast-2",
                "https://unregistered.example",
                MemberExclusions::default(),
                64,
            )
            .is_err(),
        "regional call scope fails closed for an unregistered signing region",
    )?;
    Ok(())
}

#[tokio::test]
async fn scoped_config_cache_stays_bounded_under_unique_caller_inputs() -> TestResult {
    let context = create_context(options(credentials("bounded-cache"), 64)?).await?;
    let mut kept = Vec::new();
    for index in 0..=super::MAX_SCOPED_ENDPOINTS {
        let url = format!("https://service-{index}.example");
        let scope = context.with_call_scope(
            Region::new("us-east-1"),
            &url,
            MemberExclusions::default(),
            64,
        )?;
        if index < 3 {
            kept.push(scope);
        }
    }
    let configs = context.shared.scoped_configs.lock().map_err(|_| "lock")?;
    ensure_eq(
        configs.endpoints.len(),
        super::MAX_SCOPED_ENDPOINTS,
        "the endpoint cache exceeded its bound",
    )?;
    drop(configs);
    for (index, scope) in kept.iter().enumerate() {
        ensure_eq(
            scope.endpoint_url(),
            Some(format!("https://service-{index}.example").as_str()),
            "a scope returned before the bound remained usable",
        )?;
        ensure(
            scope.sdk_config().region().is_some(),
            "a scope returned before the bound lost its region",
        )?;
    }
    for index in 0..=super::MAX_SCOPED_REGIONS {
        context.with_call_scope(
            format!("region-{index}").as_str(),
            "https://service-0.example",
            MemberExclusions::default(),
            64,
        )?;
    }
    for limit in 0..=super::MAX_BODY_LIMITS_PER_REGION {
        let scope = context.with_call_scope(
            "region-0",
            "https://service-0.example",
            MemberExclusions::default(),
            limit.saturating_add(1_000),
        )?;
        ensure_eq(
            scope.max_body_bytes(),
            limit.saturating_add(1_000),
            "a scoped body limit was lost",
        )?;
    }
    let configs_guard = context.shared.scoped_configs.lock().map_err(|_| "lock")?;
    ensure_eq(
        configs_guard.regions.len(),
        super::MAX_SCOPED_REGIONS,
        "the region cache exceeded its bound",
    )?;
    ensure(
        configs_guard
            .regions
            .values()
            .all(|limits| limits.len() <= super::MAX_BODY_LIMITS_PER_REGION),
        "a region exceeded its body-limit bound",
    )?;
    ensure_eq(
        configs_guard
            .regions
            .get("region-0")
            .map_or(0, |limits| limits.len()),
        super::MAX_BODY_LIMITS_PER_REGION,
        "the per-region body-limit cache stayed below its bound",
    )?;
    Ok(())
}

#[tokio::test]
async fn await_sdk_accepts_non_unpin_future() -> TestResult {
    let provider = credentials("test");
    let options = options(provider.clone(), 64)?;
    let cancel = options.cancellation.clone();
    let config = aws_types::SdkConfig::builder()
        .region(options.region.clone())
        .credentials_provider(provider)
        .build();
    let context = Context::new(options, config).await?;
    let outcome = context
        .await_sdk(async {
            let local = 42_u64;
            let borrowed = &local;
            tokio::task::yield_now().await;
            Ok(*borrowed)
        })
        .await?;
    ensure_eq(outcome, 42_u64, "non-unpin future value")?;
    cancel.cancel();
    let cancelled = context
        .await_sdk(async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            Ok(0_u64)
        })
        .await;
    ensure(
        matches!(
            cancelled,
            Err(err) if err.kind == crate::SdkErrorKind::Cancelled
        ),
        "cancelled future reports SdkErrorKind::Cancelled",
    )?;
    Ok(())
}
