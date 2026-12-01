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

// Tests return () and use assert!() for all error checking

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
                    match socket.read(&mut buffer[read..]).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => read += n,
                    }
                    if buffer[..read]
                        .windows(4)
                        .any(|window| window == b"\r\n\r\n")
                    {
                        break;
                    }
                }
                let request = String::from_utf8_lossy(&buffer[..read]).to_string();
                let path = match request.split_whitespace().nth(1) {
                    Some(p) => p.to_owned(),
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
                match socket.write_all(response.as_bytes()).await {
                    Ok(()) => {}
                    Err(_) => {}
                }
                match socket.shutdown().await {
                    Ok(()) => {}
                    Err(_) => {}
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
async fn loopback_http1_response_headers_are_captured_without_inventing_version() {
    let addr = spawn_server(1).await;
    assert!(addr.is_ok(), "spawn_server failed: {:?}", addr);
    let addr = addr.unwrap();
    let result = send_and_capture(addr, "/single").await;
    assert!(result.is_ok(), "send_and_capture failed: {:?}", result);
    let (metadata, status) = result.unwrap();
    assert_eq!(status, Some(200));
    assert_eq!(
        metadata
            .headers
            .get("x-amz-request-id")
            .map(|v| v.as_bytes()),
        Some(b"req-single".as_slice())
    );
    // The official connector drops the hyper response version before the
    // smithy response is built, so the observed version must stay unknown.
    assert_eq!(metadata.http_version, None);
}

#[tokio::test]
async fn overlapping_loopback_requests_keep_their_own_metadata() {
    let addr = spawn_server(2).await;
    assert!(addr.is_ok(), "spawn_server failed: {:?}", addr);
    let addr = addr.unwrap();
    let slow = tokio::spawn(async move { send_and_capture(addr, "/slow-a").await });
    let fast = send_and_capture(addr, "/fast-b").await;
    assert!(fast.is_ok(), "fast send_and_capture failed: {:?}", fast);
    let fast = fast.unwrap();
    let slow_join = slow.await;
    assert!(slow_join.is_ok(), "slow task join failed: {:?}", slow_join);
    let slow_result = slow_join.unwrap();
    assert!(
        slow_result.is_ok(),
        "slow send_and_capture failed: {:?}",
        slow_result
    );
    let slow = slow_result.unwrap();
    assert_eq!(
        fast.0.headers.get("x-amz-request-id").map(|v| v.as_bytes()),
        Some(b"req-fast-b".as_slice())
    );
    assert_eq!(
        slow.0.headers.get("x-amz-request-id").map(|v| v.as_bytes()),
        Some(b"req-slow-a".as_slice())
    );
}
