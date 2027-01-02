use std::error::Error;
use std::net::SocketAddr;
use std::time::Duration;

use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use aws_types::region::Region;
use bytes::Bytes;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

use crate::error::{SdkErrorKind, SdkServiceError};
use crate::wire_presence::WireProtocol;
use crate::{Context, ContextOptions, HttpClientOptions, shared_http_client};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const HEAD_END: &[u8] = b"\r\n\r\n";

const TAGS: &str = "<ListRoleTagsResponse><ListRoleTagsResult><Tags/><Tags/></ListRoleTagsResult></ListRoleTagsResponse>";

fn framed(status: &str, body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status}\r\nx-amzn-requestid: abc\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

fn reply(head: &[u8]) -> Option<Vec<u8>> {
    if head.starts_with(b"GET /fail ") {
        Some(framed("503 Service Unavailable", "down"))
    } else if head.starts_with(b"GET /large ") {
        Some(framed("200 OK", "0123456789ab"))
    } else if head.starts_with(b"GET /tags ") {
        Some(framed("200 OK", TAGS))
    } else if head.starts_with(b"GET /cut ") {
        Some(b"HTTP/1.1 200 OK\r\ncontent-length: 40\r\n\r\nhalf".to_vec())
    } else if head.starts_with(b"GET /stall ") {
        None
    } else {
        Some(framed("200 OK", "{\"A\":\"b\"}"))
    }
}

async fn server() -> TestResult<SocketAddr> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut pending = Vec::new();
                let mut chunk = [0_u8; 4096];
                while let Some(end) = read_head(&mut socket, &mut chunk, &mut pending).await {
                    let head: Vec<u8> = pending.drain(..end).collect();
                    let Some(body) = reply(&head) else {
                        tokio::time::sleep(Duration::from_secs(30)).await;
                        return;
                    };
                    if socket.write_all(&body).await.is_err() || head.starts_with(b"GET /cut ") {
                        return;
                    }
                }
            });
        }
    });
    Ok(address)
}

fn head_end(pending: &[u8]) -> Option<usize> {
    pending
        .windows(HEAD_END.len())
        .position(|window| window == HEAD_END)
        .map(|start| start.saturating_add(HEAD_END.len()))
}

async fn read_head(
    socket: &mut TcpStream,
    chunk: &mut [u8; 4096],
    pending: &mut Vec<u8>,
) -> Option<usize> {
    let mut end = head_end(pending);
    while let None = end {
        read_more(socket, chunk, pending).await.ok()?;
        end = head_end(pending);
    }
    end
}

async fn read_more(
    socket: &mut TcpStream,
    chunk: &mut [u8; 4096],
    pending: &mut Vec<u8>,
) -> TestResult<()> {
    match socket.read(chunk).await {
        Ok(0) | Err(_) => Err("connection closed".into()),
        Ok(read) => match chunk.get(..read) {
            Some(bytes) => {
                pending.extend_from_slice(bytes);
                Ok(())
            }
            None => Err("read beyond buffer".into()),
        },
    }
}

async fn context(
    max_body_bytes: usize,
    timeout: Duration,
    cancellation: CancellationToken,
) -> TestResult<Context> {
    let provider = SharedCredentialsProvider::new(Credentials::new(
        "access",
        "secret",
        None,
        None,
        "sdk-runtime-test",
    ));
    let options = ContextOptions {
        region: Region::new("us-east-1"),
        endpoint_url: None,
        credentials_provider: provider.clone(),
        regional_call_scopes: Vec::new(),
        timeout,
        max_body_bytes,
        cancellation,
        statistics: None,
        http_client: Some(shared_http_client(HttpClientOptions {
            native_roots: false,
            ..HttpClientOptions::default()
        })?),
    };
    let config = aws_types::SdkConfig::builder()
        .region(options.region.clone())
        .credentials_provider(provider)
        .build();
    Ok(Context::new(options, config).await?)
}

async fn plain(max_body_bytes: usize) -> TestResult<Context> {
    context(
        max_body_bytes,
        Duration::from_secs(5),
        CancellationToken::new(),
    )
    .await
}

fn get(address: SocketAddr, path: &str) -> Result<http::Request<Bytes>, SdkServiceError> {
    http::Request::get(format!("http://{address}{path}"))
        .body(Bytes::new())
        .map_err(|error| SdkServiceError::internal(error.to_string()))
}

fn failure<T>(result: Result<T, SdkServiceError>) -> TestResult<SdkServiceError> {
    match result {
        Ok(_) => Err("request unexpectedly succeeded".into()),
        Err(error) => Ok(error),
    }
}

#[tokio::test]
async fn success_returns_status_headers_version_and_body() -> TestResult {
    let address = server().await?;
    let context = plain(64).await?;
    let response = context.send_signed(async { get(address, "/ok") }).await?;
    crate::check_eq(response.status(), 200)?;
    crate::check_eq(response.body().as_ref(), &b"{\"A\":\"b\"}"[..])?;
    crate::check_eq(response.header("x-amzn-requestid"), Some("abc"))?;
    crate::check_eq(
        response
            .headers()
            .get("x-amzn-requestid")
            .map(http::HeaderValue::as_bytes),
        Some(&b"abc"[..]),
    )?;
    crate::check_eq(response.http_version(), Some(http::Version::HTTP_11))?;
    crate::check_eq(response.body_complete().is_some(), true)?;
    let names = ["A".to_owned(), "B".to_owned()];
    let (resolved_response, present) = response.presence(WireProtocol::Json, &names)?;
    crate::check_eq(present, vec![true, false])?;
    let error = resolved_response.undecodable();
    crate::check_eq(error.status.map(|status| status.as_u16()), Some(200))?;
    crate::check_eq(error.message.as_str(), "HTTP 200 OK")?;
    crate::check_eq(error.kind, SdkErrorKind::Permanent)?;
    Ok(())
}

#[tokio::test]
async fn error_status_is_a_response_and_signing_failure_is_returned() -> TestResult {
    let address = server().await?;
    let context = plain(64).await?;
    let response = context.send_signed(async { get(address, "/fail") }).await?;
    crate::check_eq(response.status(), 503)?;
    crate::check_eq(response.body().as_ref(), &b"down"[..])?;
    let error = failure(
        context
            .send_signed(async { Err(SdkServiceError::invalid_input("bad input")) })
            .await,
    )?;
    crate::check_eq(error.message.as_str(), "bad input")?;
    Ok(())
}

#[tokio::test]
async fn malformed_query_tags_fail_like_the_presence_interceptor() -> TestResult {
    let address = server().await?;
    let context = plain(256).await?;
    let response = context.send_signed(async { get(address, "/tags") }).await?;
    let names = ["Tags".to_owned()];
    let error = failure(response.presence(WireProtocol::QueryXml, &names))?;
    crate::check_eq(error.status.map(|status| status.as_u16()), Some(200))?;
    crate::check_eq(error.kind, SdkErrorKind::Permanent)?;
    crate::check_eq(error.message.starts_with("response decode failure: "), true)?;
    crate::check_eq(
        error.message.contains("inventory-wire-member-presence"),
        true,
    )?;
    Ok(())
}

#[tokio::test]
async fn oversized_body_and_refused_connection_map_like_sdk_dispatch() -> TestResult {
    let address = server().await?;
    let small = plain(4).await?;
    let error = failure(small.send_signed(async { get(address, "/large") }).await)?;
    crate::check_eq(error.kind, SdkErrorKind::Permanent)?;
    crate::check_eq(
        error
            .message
            .contains("SDK response body exceeds configured maximum of 4 bytes"),
        true,
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let closed = listener.local_addr()?;
    drop(listener);
    let context = plain(64).await?;
    let resolved_error = failure(context.send_signed(async { get(closed, "/ok") }).await)?;
    crate::check_eq(resolved_error.kind, SdkErrorKind::Transient)?;
    crate::check_eq(resolved_error.status, None)?;
    crate::check_eq(resolved_error.message.starts_with("dispatch failure"), true)?;
    Ok(())
}

#[tokio::test]
async fn a_success_body_cut_off_in_transit_is_retryable() -> TestResult {
    let address = server().await?;
    let context = plain(64).await?;
    let error = failure(context.send_signed(async { get(address, "/cut") }).await)?;
    crate::check_eq(error.kind, SdkErrorKind::Transient)?;
    Ok(())
}

#[tokio::test]
async fn timeout_and_cancellation_bound_the_whole_exchange() -> TestResult {
    let address = server().await?;
    let slow = context(64, Duration::from_millis(100), CancellationToken::new()).await?;
    let error = failure(slow.send_signed(async { get(address, "/stall") }).await)?;
    crate::check_eq(error.kind, SdkErrorKind::Timeout)?;
    let cancellation = CancellationToken::new();
    let cancelled = context(64, Duration::from_secs(5), cancellation.clone()).await?;
    cancellation.cancel();
    let next_error = failure(
        cancelled
            .send_signed(async { get(address, "/stall") })
            .await,
    )?;
    crate::check_eq(next_error.kind, SdkErrorKind::Cancelled)?;
    Ok(())
}
