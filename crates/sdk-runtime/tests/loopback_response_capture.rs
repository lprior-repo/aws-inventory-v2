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

use std::error::Error;
use std::time::Duration;

use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use inventory_sdk_runtime::{
    Context, ContextOptions, HttpClientOptions, Region, WireResponse, shared_http_client,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

type TestResult<T = ()> = Result<T, Box<dyn Error + Send + Sync>>;

fn ensure_eq<T: std::fmt::Debug + PartialEq>(actual: T, expected: T, message: &str) -> TestResult {
    if actual == expected {
        Ok(())
    } else {
        Err(
            std::io::Error::other(format!("{message}: expected {expected:?}, got {actual:?}"))
                .into(),
        )
    }
}

async fn spawn_server(
    connections: usize,
) -> Result<std::net::SocketAddr, Box<dyn Error + Send + Sync>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    tokio::spawn(async move {
        for _ in 0..connections {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            tokio::spawn(async move {
                let mut buffer = vec![0_u8; 8192];
                let mut read = 0;
                loop {
                    let Some(remaining) = buffer.get_mut(read..) else {
                        return;
                    };
                    match socket.read(remaining).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => read = read.saturating_add(n),
                    }
                    if buffer
                        .get(..read)
                        .is_some_and(|request| request.windows(4).any(|w| w == b"\r\n\r\n"))
                    {
                        break;
                    }
                }
                let Some(request) = buffer.get(..read) else {
                    return;
                };
                let owned_request = String::from_utf8_lossy(request).to_string();
                let path = match owned_request.split_whitespace().nth(1) {
                    Some(path) => path.to_owned(),
                    None => String::new(),
                };
                if path.starts_with("/slow") {
                    tokio::time::sleep(Duration::from_millis(150)).await;
                }
                let body = format!("<ok path=\"{path}\"/>");
                let response = format!(
                    "HTTP/1.1 200 OK\r\nx-amz-request-id: req-{}\r\ncontent-type: text/xml\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    path.trim_start_matches('/'),
                    body.len()
                );
                if socket.write_all(response.as_bytes()).await.is_err() {
                    return;
                }
                if let Err(error) = socket.shutdown().await {
                    eprintln!("loopback response socket shutdown failed: {error}");
                }
            });
        }
    });
    Ok(addr)
}

async fn context() -> TestResult<Context> {
    let region = Region::new("us-east-1");
    let provider = SharedCredentialsProvider::new(Credentials::new(
        "fixture", "fixture", None, None, "loopback",
    ));
    let config = aws_types::SdkConfig::builder()
        .region(region.clone())
        .credentials_provider(provider.clone())
        .build();
    Ok(Context::new(
        ContextOptions {
            region,
            endpoint_url: None,
            credentials_provider: provider,
            regional_call_scopes: Vec::new(),
            timeout: Duration::from_secs(5),
            max_body_bytes: 1024,
            cancellation: tokio_util::sync::CancellationToken::new(),
            statistics: None,
            http_client: Some(shared_http_client(HttpClientOptions {
                native_roots: false,
                ..HttpClientOptions::default()
            })?),
        },
        config,
    )
    .await?)
}

async fn send_and_capture(
    context: &Context,
    addr: std::net::SocketAddr,
    path: &str,
) -> TestResult<WireResponse> {
    let request = http::Request::get(format!("http://{addr}{path}")).body(bytes::Bytes::new())?;
    Ok(context.send_signed(async { Ok(request) }).await?)
}

#[tokio::test]
async fn loopback_http1_response_headers_and_version_are_captured() -> TestResult {
    let addr = spawn_server(1).await?;
    let response = send_and_capture(&context().await?, addr, "/single").await?;
    ensure_eq(response.status(), 200, "HTTP status")?;
    ensure_eq(
        response.header("x-amz-request-id"),
        Some("req-single"),
        "request ID",
    )?;
    ensure_eq(
        response.http_version(),
        Some(http::Version::HTTP_11),
        "HTTP version",
    )?;
    Ok(())
}

#[tokio::test]
async fn overlapping_loopback_requests_keep_their_own_metadata() -> TestResult {
    let addr = spawn_server(2).await?;
    let context = context().await?;
    let (slow, fast) = tokio::try_join!(
        send_and_capture(&context, addr, "/slow-a"),
        send_and_capture(&context, addr, "/fast-b"),
    )?;
    ensure_eq(
        fast.header("x-amz-request-id"),
        Some("req-fast-b"),
        "fast request ID",
    )?;
    ensure_eq(
        slow.header("x-amz-request-id"),
        Some("req-slow-a"),
        "slow request ID",
    )
}
