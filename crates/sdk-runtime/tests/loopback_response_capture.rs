//! Real loopback HTTP/1.1 fixtures: requests travel through the official
//! smithy HTTP connector stack (`shared_http_client`) over TCP, and the captured
//! response is produced by `ResponseCaptureInterceptor` exactly as the SDK
//! orchestrator would invoke it.

use std::error::Error;
use std::time::Duration;

use aws_smithy_runtime_api::client::{
    http::{HttpClient, HttpConnector, HttpConnectorSettings},
    interceptors::{
        Intercept,
        context::{FinalizerInterceptorContextRef, Input, InterceptorContext, Output},
    },
    orchestrator::HttpRequest,
    runtime_components::RuntimeComponentsBuilder,
};
use aws_smithy_types::config_bag::ConfigBag;
use inventory_sdk_runtime::{HttpClientOptions, response_capture, shared_http_client};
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

/// Serves `connections` HTTP/1.1 connections; `/slow` delays so two requests overlap.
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
                let request = String::from_utf8_lossy(request).to_string();
                let path = match request.split_whitespace().nth(1) {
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

async fn send_and_capture(
    addr: std::net::SocketAddr,
    path: &str,
) -> Result<(inventory_sdk_runtime::ResponseMetadata, Option<u16>), Box<dyn Error + Send + Sync>> {
    let client = shared_http_client(HttpClientOptions::default())?;
    let components = RuntimeComponentsBuilder::for_tests()
        .with_time_source(Some(aws_smithy_async::time::SystemTimeSource::new()))
        .build()?;
    let connector = client.http_connector(&HttpConnectorSettings::builder().build(), &components);
    let request = HttpRequest::get(format!("http://{addr}{path}"))?;
    let response: aws_smithy_runtime_api::client::orchestrator::HttpResponse =
        connector.call(request).await?;
    let status = Some(u16::from(response.status()));

    let (capture, interceptor) = response_capture();
    let mut context = InterceptorContext::new(Input::erase(()));
    context.set_response(response);
    context.set_output_or_error(Ok(Output::erase(())));
    let context = FinalizerInterceptorContextRef::from(&context);
    interceptor.read_after_execution(&context, &components, &mut ConfigBag::base())?;
    Ok((capture.take()?, status))
}

#[tokio::test]
async fn loopback_http1_response_headers_are_captured_without_inventing_version() -> TestResult {
    let addr = spawn_server(1).await?;
    let (metadata, status) = send_and_capture(addr, "/single").await?;
    ensure_eq(status, Some(200), "HTTP status")?;
    ensure_eq(
        metadata
            .headers
            .get("x-amz-request-id")
            .map(|value| value.as_bytes()),
        Some(b"req-single".as_slice()),
        "request ID",
    )?;
    // The official connector drops the hyper response version before the
    // smithy response is built, so the observed version must stay unknown.
    ensure_eq(metadata.http_version, None, "HTTP version")?;
    Ok(())
}

#[tokio::test]
async fn overlapping_loopback_requests_keep_their_own_metadata() -> TestResult {
    let addr = spawn_server(2).await?;
    let slow = tokio::spawn(async move { send_and_capture(addr, "/slow-a").await });
    let fast = send_and_capture(addr, "/fast-b").await?;
    let slow = slow.await??;
    ensure_eq(
        fast.0
            .headers
            .get("x-amz-request-id")
            .map(|value| value.as_bytes()),
        Some(b"req-fast-b".as_slice()),
        "fast request ID",
    )?;
    ensure_eq(
        slow.0
            .headers
            .get("x-amz-request-id")
            .map(|value| value.as_bytes()),
        Some(b"req-slow-a".as_slice()),
        "slow request ID",
    )?;
    Ok(())
}
