use std::error::Error;
use std::time::Duration;

use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use aws_types::region::Region;
use inventory_core::record::{FieldId, MemberExclusions};
use tokio_util::sync::CancellationToken;

use super::{ClientCacheKey, ClientFlight, Context, ContextOptions};
use std::fmt::Debug;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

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
        credential_scope: "same-label".to_owned(),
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
async fn client_cache_is_context_local_and_body_limit_scoped() -> TestResult {
    let first = create_context(options(credentials("first"), 64)?).await?;
    let second = create_context(options(credentials("second"), 64)?).await?;

    ensure_eq(
        first.sdk_client("test-service", 64, || 1_u8)?,
        1,
        "first client",
    )?;
    ensure_eq(
        first.sdk_client("test-service", 64, || 2_u8)?,
        1,
        "cached client",
    )?;
    ensure_eq(
        second.sdk_client("test-service", 64, || 3_u8)?,
        3,
        "second client",
    )?;

    let exclusions = MemberExclusions::new([FieldId::new(7)?])?;
    let excluded = first.with_exclusions(exclusions);
    ensure_eq(excluded.exclusions(), exclusions, "configured exclusions")?;
    ensure_eq(
        first.exclusions(),
        MemberExclusions::default(),
        "original exclusions",
    )?;
    ensure_eq(
        excluded.sdk_client("test-service", 64, || 9_u8)?,
        1,
        "excluded client",
    )?;

    let smaller = first.with_max_body_bytes(32)?;
    ensure_eq(
        smaller.sdk_client("test-service", 32, || 4_u8)?,
        4,
        "smaller client",
    )?;
    ensure(
        first.sdk_client("test-service", 32, || 5_u8).is_err(),
        "first sdk_client (small limit) should have failed",
    )?;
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
        first.exclusions(),
        MemberExclusions::default(),
        "original scoped exclusions",
    )?;
    ensure_eq(excluded.exclusions(), exclusions, "scoped exclusions")?;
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
            .len(),
        4,
        "distinct scope keys",
    )?;
    Ok(())
}
#[tokio::test]
async fn discovery_client_cache_is_region_scoped() -> TestResult {
    let context = create_context(options(credentials("discovery"), 64)?).await?;
    let other_region = context.with_scope(Region::new("us-west-2"), None);
    ensure_eq(
        other_region
            .sdk_config()
            .region()
            .map(|region| region.as_ref()),
        Some("us-west-2"),
        "scoped SDK region",
    )?;
    let first = context
        .sdk_client_with_reloader("discovery-service", 64, || async {
            Ok((1_u8, std::future::ready(())))
        })
        .await?;
    let cached = context
        .sdk_client_with_reloader("discovery-service", 64, || async {
            Ok((2_u8, std::future::ready(())))
        })
        .await?;
    let regional = other_region
        .sdk_client_with_reloader("discovery-service", 64, || async {
            Ok((3_u8, std::future::ready(())))
        })
        .await?;

    ensure_eq(first, 1, "first discovery client")?;
    ensure_eq(cached, 1, "cached discovery client")?;
    ensure_eq(regional, 3, "regional discovery client")?;
    Ok(())
}
#[tokio::test]
async fn cached_discovery_client_keeps_one_reloader() -> TestResult {
    let context = create_context(options(credentials("reload-cache"), 64)?).await?;
    let refresh_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let refresh_started = Arc::new(tokio::sync::Notify::new());
    let first_count = refresh_count.clone();
    let first_started = refresh_started.clone();
    let first = context
        .sdk_client_with_reloader("reload-service", 64, || async move {
            Ok((1_u8, async move {
                first_count.fetch_add(1, Ordering::SeqCst);
                first_started.notify_one();
            }))
        })
        .await?;
    refresh_started.notified().await;
    let cached = context
        .sdk_client_with_reloader("reload-service", 64, || async {
            Ok((2_u8, std::future::ready(())))
        })
        .await?;

    ensure_eq(first, 1, "first reloader client")?;
    ensure_eq(cached, 1, "cached reloader client")?;
    ensure_eq(
        refresh_count.load(Ordering::SeqCst),
        1,
        "reloader refresh count",
    )?;
    Ok(())
}
#[tokio::test]
async fn simultaneous_discovery_misses_share_one_setup() -> TestResult {
    let context = create_context(options(credentials("single-flight"), 64)?).await?;
    let setup_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let gate = Arc::new(tokio::sync::Semaphore::new(0));
    let started = Arc::new(tokio::sync::Notify::new());
    let first_context = context.clone();
    let second_context = context;
    let first_count = setup_count.clone();
    let second_count = setup_count.clone();
    let first_gate = gate.clone();
    let second_gate = gate.clone();
    let first_started = started.clone();
    let second_started = started.clone();
    let calls = tokio::spawn(async move {
        tokio::join!(
            first_context.sdk_client_with_reloader("single-flight-service", 64, move || {
                first_count.fetch_add(1, Ordering::SeqCst);
                first_started.notify_one();
                async move {
                    match first_gate.acquire().await {
                        Ok(permit) => {
                            permit.forget();
                            Ok((1_u8, std::future::ready(())))
                        }
                        Err(_) => Err(super::SdkServiceError::internal(
                            "discovery setup gate closed",
                        )),
                    }
                }
            }),
            second_context.sdk_client_with_reloader("single-flight-service", 64, move || {
                second_count.fetch_add(1, Ordering::SeqCst);
                second_started.notify_one();
                async move {
                    match second_gate.acquire().await {
                        Ok(permit) => {
                            permit.forget();
                            Ok((2_u8, std::future::ready(())))
                        }
                        Err(_) => Err(super::SdkServiceError::internal(
                            "discovery setup gate closed",
                        )),
                    }
                }
            })
        )
    });
    started.notified().await;
    gate.add_permits(1);
    let (first, second) = calls.await?;

    ensure_eq(first?, 1, "first single-flight client")?;
    ensure_eq(second?, 1, "second single-flight client")?;
    ensure_eq(setup_count.load(Ordering::SeqCst), 1, "setup count")?;
    Ok(())
}

#[tokio::test]
async fn discovery_claim_after_leader_completion_uses_cached_client() -> TestResult {
    let context = create_context(options(credentials("discovery-claim-race"), 64)?).await?;
    let key = ClientCacheKey {
        service: "race-service",
        client_type: std::any::TypeId::of::<u8>(),
        region: Arc::from(context.region().as_ref()),
        endpoint_url: None,
        max_body_bytes: 64,
    };
    let leader = context.claim_discovery_flight::<u8>(&key)?;
    let guard = match leader {
        ClientFlight::Leader(guard) => guard,
        _ => return Err(std::io::Error::other("expected discovery leader").into()),
    };
    context.cache_discovered_client(key.clone(), 9_u8)?;
    drop(guard);

    match context.claim_discovery_flight::<u8>(&key)? {
        ClientFlight::Cached(client) => ensure_eq(client, 9, "cached discovery client")?,
        _ => return Err(std::io::Error::other("late claim missed the cached client").into()),
    }
    Ok(())
}

#[tokio::test]
async fn loopback_endpoint_override_never_starts_discovery() -> TestResult {
    let mut options = options(credentials("loopback"), 64)?;
    options.endpoint_url = Some("http://127.0.0.1:9".to_owned());
    let context = create_context(options).await?;
    let called = Arc::new(AtomicBool::new(false));
    let build_called = called.clone();

    let result = context
        .sdk_client_with_reloader("discovery-service", 64, move || async move {
            build_called.store(true, Ordering::SeqCst);
            Ok((1_u8, std::future::ready(())))
        })
        .await;

    ensure(result.is_err(), "endpoint override setup should fail")?;
    ensure(
        !called.load(Ordering::SeqCst),
        "endpoint override should not start discovery",
    )?;
    ensure_eq(
        context.endpoint_url(),
        Some("http://127.0.0.1:9"),
        "endpoint URL",
    )?;
    Ok(())
}
#[tokio::test]
async fn discovery_initialization_preserves_cancellation() -> TestResult {
    let options = options(credentials("cancelled-discovery"), 64)?;
    let cancellation = options.cancellation.clone();
    let context = create_context(options).await?;
    let result = context
        .sdk_client_with_reloader("cancelled-service", 64, move || {
            cancellation.cancel();
            async {
                std::future::pending::<
                    Result<(u8, std::future::Ready<()>), crate::SdkServiceError>,
                >()
                .await
            }
        })
        .await;
    let error_kind = match result {
        Ok(_) => None,
        Err(error) => Some(error.kind),
    };

    ensure_eq(
        error_kind,
        Some(crate::SdkErrorKind::Cancelled),
        "cancelled discovery error kind",
    )?;
    Ok(())
}
