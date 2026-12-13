use std::io;
use std::sync::Arc;
use std::time::Duration;

use aws_smithy_runtime_api::client::http::HttpConnector;
use aws_smithy_runtime_api::client::orchestrator::HttpRequest;
use bytes::Bytes;
use http_body_util::BodyExt;
use rustls_pki_types::PrivatePkcs8KeyDer;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::Notify;
use tokio_rustls::TlsAcceptor;

use super::super::{HttpClientOptions, build_sdk_client};
use crate::check_eq;
use crate::stats::SharedStatistics;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[tokio::test]
async fn pooled_checkout_releases_pending_tls_before_response_headers() -> TestResult {
    tokio::time::timeout(Duration::from_secs(5), run_race()).await?
}

async fn run_race() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let identity = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_owned()])?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(
            vec![identity.cert.der().clone()],
            PrivatePkcs8KeyDer::from(identity.signing_key.serialize_der()).into(),
        )?;
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let client = build_sdk_client(HttpClientOptions {
        native_roots: false,
        extra_ca_pem: Some(identity.cert.pem().into_bytes()),
        connect_timeout: Duration::from_secs(30),
        ..HttpClientOptions::default()
    })?;
    let stats = SharedStatistics::default();
    stats.track_socket_telemetry(&client.telemetry);

    let first_seen = Notify::new();
    let server = async {
        let (stream, _) = listener.accept().await?;
        let mut stream = BufReader::new(acceptor.accept(stream).await?);
        read_get(&mut stream, "first").await?;
        first_seen.notify_one();
        // Force a second TCP connection. Hold its TLS handshake open while
        // the first socket becomes available for Hyper to reuse.
        let (mut spare, _) = listener.accept().await?;
        check_eq(spare.read_u8().await?, 0x16)?;
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\na")
            .await?;
        stream.flush().await?;
        read_get(&mut stream, "second").await?;
        // The pooled request has reached the server. Withhold its response
        // headers until the losing TLS setup closes. Cleanup at headers or
        // body consumption would deadlock here and hit the test deadline.
        tokio::io::copy(&mut spare, &mut tokio::io::sink()).await?;
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\n")
            .await?;
        stream.flush().await?;
        stream.write_all(b"b").await?;
        stream.shutdown().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    };
    let send = async |path: &'static str, expected: &'static [u8]| {
        if path == "second" {
            first_seen.notified().await;
        }
        let req = HttpRequest::get(format!("https://{address}/{path}"))?;
        let mut response = client.connector().call(req).await?;
        check_eq(response.status().as_u16(), 200)?;
        let body = response
            .body_mut()
            .collect()
            .await
            .map_err(io::Error::other)?
            .to_bytes();
        check_eq(body, Bytes::from_static(expected))?;
        Ok::<_, Box<dyn std::error::Error>>(())
    };
    tokio::try_join!(server, send("first", b"a"), send("second", b"b"))?;
    let counts = stats.snapshot();
    check_eq(counts.connections_opened, 2)?;
    check_eq(counts.timeouts, 0)?;
    check_eq(counts.dns_deadlines, 0)?;
    check_eq(counts.tcp_deadlines, 0)?;
    check_eq(counts.tls_deadlines, 0)?;
    Ok(())
}

async fn read_get(
    stream: &mut (impl tokio::io::AsyncBufRead + Unpin),
    path: &str,
) -> io::Result<()> {
    let mut line = String::new();
    stream.read_line(&mut line).await?;
    check_eq(line, format!("GET /{path} HTTP/1.1\r\n"))?;
    loop {
        let mut header = String::new();
        if stream.read_line(&mut header).await? == 0 {
            return Err(io::Error::other("incomplete request"));
        }
        if header == "\r\n" {
            return Ok(());
        }
    }
}
