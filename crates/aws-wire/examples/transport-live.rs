use aws_config::BehaviorVersion;
use aws_credential_types::provider::{ProvideCredentials, SharedCredentialsProvider};
use aws_wire::{
    sign::{self, Body, Credentials, PathMode, PayloadHeader, Region, Scope, SigningName},
    transport::{Client, Config},
};
use bytes::Bytes;
use http::{HeaderMap, HeaderValue, Method, Request, header::CONTENT_TYPE};
use std::{
    error::Error,
    time::{Duration, Instant, SystemTime},
};
use tokio::task::JoinSet;

const PROFILE: &str = "inv-sportsfan56";
const REGION: &str = "us-east-1";
const URI: &str = "https://ec2.us-east-1.amazonaws.com/";
const BODY: &[u8] = b"Action=DescribeRegions&Version=2016-11-15";
const REQUESTS: usize = 500;
const CONCURRENCY: usize = 64;

#[derive(Clone, Copy)]
enum PoolConfig {
    OriginMain,
    Current,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let mode = match std::env::args().nth(1).as_deref() {
        Some("origin-main") => PoolConfig::OriginMain,
        Some("current") => PoolConfig::Current,
        _ => return Err("usage: transport-live <origin-main|current>".into()),
    };
    let (client, headers, body) = prepare(mode).await?;
    let signed_at = headers
        .get("x-amz-date")
        .ok_or("signer omitted x-amz-date")?
        .to_str()?;
    println!("signed_at={signed_at}");
    let started = Instant::now();
    run_burst(client.clone(), headers, body).await?;
    let elapsed = started.elapsed();
    if elapsed.is_zero() {
        return Err("burst elapsed time rounded to zero".into());
    }
    let statistics = client.statistics();
    let requests = f64::from(u32::try_from(REQUESTS)?);
    println!(
        "mode={} requests={} concurrency={} elapsed_ms={:.3} requests_per_second={:.1} connections_opened={} connections_open={} requests_reused={} handshake_ns={}",
        mode.name(),
        REQUESTS,
        CONCURRENCY,
        elapsed.as_secs_f64() * 1_000.0,
        requests / elapsed.as_secs_f64(),
        statistics.connections_opened,
        statistics.connections_open,
        statistics.requests_reused,
        statistics.handshake_ns,
    );
    Ok(())
}

async fn prepare(
    mode: PoolConfig,
) -> Result<(Client, HeaderMap, Bytes), Box<dyn Error + Send + Sync>> {
    let provider_config = aws_config::provider_config::ProviderConfig::without_region()
        .with_region(Some(aws_types::region::Region::new(REGION)));
    let profile = aws_config::profile::ProfileFileCredentialsProvider::builder()
        .profile_name(PROFILE)
        .configure(&provider_config)
        .build();
    let shared = aws_config::defaults(BehaviorVersion::latest())
        .profile_name(PROFILE)
        .region(aws_types::region::Region::new(REGION))
        .credentials_provider(SharedCredentialsProvider::new(profile))
        .load()
        .await;
    let provider = shared
        .credentials_provider()
        .ok_or("profile has no credentials provider")?;
    let raw = provider.provide_credentials().await?;

    let credentials = Credentials::new(
        raw.access_key_id(),
        raw.secret_access_key(),
        raw.session_token(),
    )?;
    let method = Method::POST;
    let mut headers = HeaderMap::new();
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("application/x-www-form-urlencoded; charset=utf-8"),
    );
    let signed = sign::sign(
        &credentials,
        &Scope {
            region: Region::new(REGION)?,
            name: SigningName::new("ec2")?,
        },
        SystemTime::now(),
        sign::Request {
            method: &method,
            uri: URI,
            headers: &headers,
            body: Body::Bytes(BODY),
            payload_header: PayloadHeader::Omit,
        },
        PathMode::Standard,
    )?;
    headers.extend(signed);
    let body = Bytes::from_static(BODY);
    let mut config = Config::default();
    if matches!(mode, PoolConfig::OriginMain) {
        config.max_connections = 128;
        config.idle_timeout = Duration::from_secs(1);
        config.pool_idle_per_host = 2;
    }
    Ok((Client::new(config)?, headers, body))
}

async fn run_burst(
    client: Client,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let mut pending = JoinSet::new();
    for _ in 0..CONCURRENCY {
        pending.spawn(send_one(client.clone(), headers.clone(), body.clone()));
    }
    let mut scheduled = CONCURRENCY;
    while let Some(result) = pending.join_next().await {
        result??;
        if scheduled < REQUESTS {
            pending.spawn(send_one(client.clone(), headers.clone(), body.clone()));
            scheduled = scheduled
                .checked_add(1)
                .ok_or("scheduled request counter overflow")?;
        }
    }
    if scheduled != REQUESTS {
        return Err("request burst ended before all calls were scheduled".into());
    }
    Ok(())
}

async fn send_one(
    client: Client,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let mut request = Request::builder()
        .method(Method::POST)
        .uri(URI)
        .body(body)?;
    *request.headers_mut() = headers;
    let response = client.send(request).await?;
    if !response.status.is_success() {
        return Err(format!(
            "DescribeRegions returned {}: {}",
            response.status,
            String::from_utf8_lossy(&response.body)
        )
        .into());
    }
    Ok(())
}

impl PoolConfig {
    const fn name(self) -> &'static str {
        match self {
            Self::OriginMain => "origin-main",
            Self::Current => "current",
        }
    }
}
