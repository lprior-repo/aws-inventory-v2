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

use super::*;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::Mutex,
    task::JoinSet,
};
use tokio_rustls::{TlsAcceptor, rustls};
use tokio_util::sync::CancellationToken;

mod fanout;
pub(super) use fanout::Fanout;

pub(super) struct Peer {
    pub endpoint: String,
    pub ca: PathBuf,
    stop: CancellationToken,
    tasks: JoinSet<TestResult>,
}

#[derive(Default)]
pub(super) struct Rejections {
    pub retry_requests: std::sync::atomic::AtomicUsize,
    pub requested: tokio::sync::Notify,
    pub release: tokio::sync::Notify,
}

#[derive(Default)]
pub(super) struct ContinuationPause {
    pub requested: tokio::sync::Notify,
    pub release: CancellationToken,
    item_queries: Mutex<Vec<Option<String>>>,
}

impl ContinuationPause {
    pub(super) async fn take_item_queries(&self) -> Vec<Option<String>> {
        std::mem::take(&mut *self.item_queries.lock().await)
    }
}

pub(super) enum Mode {
    Normal,
    #[cfg(feature = "memory-shadow")]
    AlternateAccount,
    Reject(Arc<Rejections>),
    PauseFirstContinuation(Arc<ContinuationPause>),
    Vanishing(Arc<std::sync::atomic::AtomicBool>),
    Fanout(Arc<Fanout>),
    CountDescribeRegions(Arc<std::sync::atomic::AtomicUsize>),
}

impl Peer {
    pub async fn start(root: &Path, mode: Mode) -> TestResult<Self> {
        let (acceptor, ca) = certificates(root)?;
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let endpoint = format!("https://localhost:{}", listener.local_addr()?.port());
        let stop = CancellationToken::new();
        let mut tasks = JoinSet::new();
        tasks.spawn(serve(listener, acceptor, stop.clone(), mode));
        Ok(Self {
            endpoint,
            ca,
            stop,
            tasks,
        })
    }

    pub async fn stop(mut self) -> TestResult {
        self.stop.cancel();
        while let Some(result) = self.tasks.join_next().await {
            result??;
        }
        Ok(())
    }
}

fn certificates(root: &Path) -> TestResult<(TlsAcceptor, PathBuf)> {
    let mut parameters = rcgen::CertificateParams::new(vec!["control-fixture-ca".into()])?;
    parameters.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
    let authority_key = rcgen::KeyPair::generate()?;
    let authority = parameters.self_signed(&authority_key)?;
    let issuer = rcgen::Issuer::from_params(&parameters, &authority_key);
    let key = rcgen::KeyPair::generate()?;
    let leaf = rcgen::CertificateParams::new(vec!["localhost".into()])?.signed_by(&key, &issuer)?;
    let ca = root.join("control-ca.pem");
    std::fs::write(&ca, authority.pem())?;
    let private_key = rustls::pki_types::PrivateKeyDer::Pkcs8(
        rustls::pki_types::PrivatePkcs8KeyDer::from(key.serialize_der()),
    );
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(vec![leaf.der().clone()], private_key)?;
    Ok((TlsAcceptor::from(Arc::new(config)), ca))
}

async fn serve(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    stop: CancellationToken,
    mode: Mode,
) -> TestResult {
    if let Mode::Fanout(state) = mode {
        return fanout::serve(listener, acceptor, stop, state).await;
    }
    let inner_mode = Arc::new(mode);
    let concurrent = matches!(*inner_mode, Mode::PauseFirstContinuation(_));
    let mut connections = JoinSet::new();
    let mut budget = 32_u8;
    while budget > 0 || !connections.is_empty() {
        tokio::select! {
            () = stop.cancelled() => return Ok(()),
            accepted = listener.accept(), if budget > 0 && (concurrent || connections.is_empty()) => {
                let (socket, _) = accepted?;
                budget -= 1;
                let acceptor_copy = acceptor.clone();
                let mode_copy = Arc::clone(&inner_mode);
                connections.spawn(async move {
                    tokio::time::timeout(Duration::from_secs(10), handle(socket, &acceptor_copy, &mode_copy)).await?
                });
            }
            Some(finished) = connections.join_next(), if !connections.is_empty() => {
                if let Err(error) = finished?
                    && !client_left(error.as_ref())
                {
                    return Err(error);
                }
            }
        }
    }
    Err("control peer exhausted its fixed request budget".into())
}

fn client_left(error: &(dyn std::error::Error + 'static)) -> bool {
    use std::io::ErrorKind;
    error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|item_error| {
            matches!(
                item_error.kind(),
                ErrorKind::BrokenPipe
                    | ErrorKind::ConnectionAborted
                    | ErrorKind::ConnectionReset
                    | ErrorKind::UnexpectedEof
            )
        })
}

async fn handle(socket: tokio::net::TcpStream, acceptor: &TlsAcceptor, mode: &Mode) -> TestResult {
    let mut resolved_socket = acceptor.accept(socket).await?;
    let request = read_request(&mut resolved_socket).await?;
    let Some((status, body)) = response(&request, mode).await? else {
        return Ok(());
    };
    write(&mut resolved_socket, status, &body).await
}

async fn read_request(socket: &mut (impl AsyncReadExt + Unpin)) -> TestResult<Vec<u8>> {
    let mut bytes = Vec::with_capacity(32_768);
    let mut buffer = [0; 2048];
    let mut header_end = None;
    for _ in 0..16 {
        let count = socket.read(&mut buffer).await?;
        if count == 0 {
            return Err("request ended before headers".into());
        }
        bytes.extend_from_slice(buffer.get(..count).ok_or("read length exceeds buffer")?);
        header_end = bytes.windows(4).position(|part| part == b"\r\n\r\n");
        if header_end.is_some() {
            break;
        }
    }
    let resolved_header_end =
        header_end.ok_or("control peer request exceeds fixed header budget")?;
    let header = std::str::from_utf8(
        bytes
            .get(..resolved_header_end)
            .ok_or("request header boundary exceeds buffer")?,
    )?;
    let content_length = header
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then_some(value.trim())
        })
        .map_or(Ok(0), |value| value.parse::<usize>())?;
    if content_length > 16_384 {
        return Err("control peer request body exceeds fixed budget".into());
    }
    let request_length = resolved_header_end
        .checked_add(4)
        .and_then(|length| length.checked_add(content_length))
        .ok_or("request length overflow")?;
    for _ in 0..16 {
        if bytes.len() >= request_length {
            return Ok(bytes);
        }
        let count = socket.read(&mut buffer).await?;
        if count == 0 {
            return Err("request body ended before content length".into());
        }
        bytes.extend_from_slice(buffer.get(..count).ok_or("read length exceeds buffer")?);
    }
    Err("control peer request exceeds fixed body budget".into())
}

async fn response(bytes: &[u8], mode: &Mode) -> TestResult<Option<(&'static str, String)>> {
    let request = std::str::from_utf8(bytes)?;
    let line = request.lines().next().ok_or("request line absent")?;
    if !line.starts_with("POST ") || !line.ends_with(" HTTP/1.1") {
        return Err("unexpected request method/version".into());
    }
    if !request
        .lines()
        .any(|item_line| item_line.to_ascii_lowercase().starts_with("authorization:"))
    {
        return Err("request was not signed".into());
    }
    let operation = operation_name(request)?;
    if record_and_pause_continuation(request, operation, mode).await {
        return Ok(None);
    }
    if let Mode::Vanishing(vanished) = mode
        && operation == "ListQueues"
        && vanished.load(std::sync::atomic::Ordering::Acquire)
    {
        return Ok(Some((
            "200 OK",
            r#"{"QueueUrls":["https://sqs.us-east-1.amazonaws.com/123456789012/queue-two"]}"#
                .to_owned(),
        )));
    }
    if let Mode::Fanout(state) = mode
        && let Some(body) = state.response(request, operation).await?
    {
        return Ok(Some(("200 OK", body.to_owned())));
    }
    if let Mode::CountDescribeRegions(count) = mode
        && operation == "DescribeRegions"
    {
        count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    if let Mode::Reject(failures) = mode {
        match operation {
            "DescribeRegions"
                if failures
                    .retry_requests
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                    == 0 =>
            {
                return Ok(Some((
                    "500 Internal Server Error",
                    "<Response><Errors><Error><Code>InternalFailure</Code><Message>retry</Message></Error></Errors></Response>".to_owned(),
                )));
            }
            "ListQueues" => {
                failures.requested.notify_one();
                failures.release.notified().await;
                return Ok(Some((
                    "403 Forbidden",
                    r#"{"__type":"AccessDenied","message":"not authorized"}"#.to_owned(),
                )));
            }
            _ => {}
        }
    }
    let account = response_account(mode);
    let body = match operation {
        "GetCallerIdentity" => {
            format!("<GetCallerIdentityResponse><GetCallerIdentityResult><Account>{account}</Account><Arn>arn:aws:sts::{account}:assumed-role/test/session</Arn><UserId>test</UserId></GetCallerIdentityResult></GetCallerIdentityResponse>")
        }
        "DescribeRegions" => {
            "<DescribeRegionsResponse><regionInfo><item><regionName>us-east-1</regionName><endpoint>ec2.us-east-1.amazonaws.com</endpoint><optInStatus>opt-in-not-required</optInStatus></item></regionInfo></DescribeRegionsResponse>".to_owned()
        }
        "ListQueues" if request_body(request).contains(r#""NextToken":"next""#) => {
            format!(r#"{{"QueueUrls":["https://sqs.us-east-1.amazonaws.com/{account}/queue-two"]}}"#)
        }
        "ListQueues" => {
            format!(r#"{{"QueueUrls":["https://sqs.us-east-1.amazonaws.com/{account}/queue-one"],"NextToken":"next"}}"#)
        }
        "GetQueueAttributes" if request_body(request).contains("queue-one") => {
            format!(r#"{{"Attributes":{{"QueueArn":"arn:aws:sqs:us-east-1:{account}:queue-one","VisibilityTimeout":"30","ApproximateNumberOfMessages":"3","LastModifiedTimestamp":"42"}}}}"#)
        }
        "GetQueueAttributes" => {
            format!(r#"{{"Attributes":{{"QueueArn":"arn:aws:sqs:us-east-1:{account}:queue-two","VisibilityTimeout":"30","ApproximateNumberOfMessages":"3","LastModifiedTimestamp":"42"}}}}"#)
        }
        _ => return Err(format!("unexpected SDK operation: {operation}").into()),
    };
    Ok(Some(("200 OK", body)))
}

fn response_account(mode: &Mode) -> &'static str {
    match mode {
        #[cfg(feature = "memory-shadow")]
        Mode::AlternateAccount => "210987654321",
        _ => "123456789012",
    }
}

fn operation_name(request: &str) -> TestResult<&str> {
    if let Some(target) = request
        .lines()
        .find(|line| line.to_ascii_lowercase().starts_with("x-amz-target:"))
    {
        return target
            .split_once(':')
            .and_then(|(_, value)| value.trim().rsplit('.').next())
            .ok_or_else(|| "SDK target operation absent".into());
    }
    request_body(request)
        .split('&')
        .find_map(|part| part.strip_prefix("Action="))
        .ok_or_else(|| "query protocol action absent".into())
}

fn request_body(request: &str) -> &str {
    request.split_once("\r\n\r\n").map_or("", |(_, body)| body)
}

async fn record_and_pause_continuation(request: &str, operation: &str, mode: &Mode) -> bool {
    let Mode::PauseFirstContinuation(pause) = mode else {
        return false;
    };
    if operation == "GetQueueAttributes" && !pause.release.is_cancelled() {
        pause.release.cancelled().await;
        return true;
    }
    if operation != "ListQueues" {
        return false;
    }
    let token = serde_json::from_str::<serde_json::Value>(request_body(request))
        .ok()
        .and_then(|value| {
            value
                .get("NextToken")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        });
    pause
        .item_queries
        .lock()
        .await
        .push(token.as_ref().map(|value| format!("marker={value}")));
    if token.as_deref() != Some("next") || pause.release.is_cancelled() {
        return false;
    }
    pause.requested.notify_one();
    pause.release.cancelled().await;
    true
}

async fn write(socket: &mut (impl AsyncWriteExt + Unpin), status: &str, body: &str) -> TestResult {
    let content_type = if body.starts_with('{') {
        "application/x-amz-json-1.0"
    } else {
        "text/xml"
    };
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    socket.write_all(header.as_bytes()).await?;
    socket.write_all(body.as_bytes()).await?;
    socket.shutdown().await?;
    Ok(())
}
