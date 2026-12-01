use std::{future::Future, io, path::PathBuf, time::Duration};
use tokio::{io::AsyncWriteExt, net::TcpListener};
use tokio_rustls::TlsAcceptor;

#[path = "../support/loopback_tls.rs"]
mod loopback_tls;
use loopback_tls::Socket;

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const ITEMS: &str = r#"{"Items":[{"Id":"one"},{"Id":"two"}],"NextToken":"do-not-fetch"}"#;
const UNSUPPORTED: &str = r#"{"__type":"UnsupportedOperation","message":"not served"}"#;

pub struct Server {
    listener: TcpListener,
    acceptor: TlsAcceptor,
    pub ca: PathBuf,
    _work: tempfile::TempDir,
}

impl Server {
    pub async fn new() -> TestResult<Self> {
        let work = tempfile::tempdir()?;
        let ca = work.path().join("ca.pem");
        let certificate = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()])?;
        tokio::fs::write(&ca, certificate.cert.pem()).await?;
        let acceptor = loopback_tls::acceptor(&certificate)?;
        Ok(Self {
            listener: TcpListener::bind("127.0.0.1:0").await?,
            acceptor,
            ca,
            _work: work,
        })
    }

    pub fn endpoint(&self) -> io::Result<String> {
        Ok(format!("https://{}", self.listener.local_addr()?))
    }

    pub async fn capture_with<T>(
        &self,
        probe: impl Future<Output = TestResult<T>>,
        respond: impl Fn(&str) -> TestResult<(u16, &'static str)>,
    ) -> TestResult<(T, Vec<String>)> {
        let mut requests = Vec::new();
        let result = tokio::time::timeout(Duration::from_secs(60), async {
            tokio::select! {
                biased;
                error = self.record(&mut requests, respond) => Err(error),
                result = probe => result,
            }
        })
        .await
        .map_err(|_| {
            io::Error::other(format!("probe timed out; received requests: {requests:?}"))
        })??;
        Ok((result, requests))
    }

    async fn record(
        &self,
        requests: &mut Vec<String>,
        respond: impl Fn(&str) -> TestResult<(u16, &'static str)>,
    ) -> Box<dyn std::error::Error> {
        loop {
            if let Err(error) = self.record_one(requests, &respond).await {
                return error;
            }
        }
    }

    async fn record_one(
        &self,
        requests: &mut Vec<String>,
        respond: &impl Fn(&str) -> TestResult<(u16, &'static str)>,
    ) -> TestResult {
        let (socket, _) = self.listener.accept().await?;
        let mut socket = self.acceptor.accept(socket).await?;
        let request = read_request(&mut socket).await?;
        requests.push(request);
        let (status, body) = respond(requests.last().ok_or("missing recorded request")?)?;
        reply(&mut socket, status, body).await
    }

    pub async fn serve_until(
        &self,
        bodies: &[&str],
        mut completed: tokio::sync::oneshot::Receiver<()>,
    ) -> TestResult<Vec<String>> {
        let mut requests = Vec::new();
        for _ in 0..=32 {
            let (socket, _) = tokio::select! {
                _ = &mut completed => return Ok(requests),
                socket = self.listener.accept() => socket?,
            };
            let body = bodies
                .get(requests.len())
                .ok_or("unexpected comparison request")?;
            let mut socket = self.acceptor.accept(socket).await?;
            requests.push(read_request(&mut socket).await?);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/x-amz-json-1.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len(),
            );
            socket.write_all(response.as_bytes()).await?;
            socket.shutdown().await?;
        }
        Err("comparison test request bound exceeded".into())
    }
}

async fn read_request(socket: &mut Socket) -> io::Result<String> {
    loopback_tls::read_request(
        socket,
        "probe test request head exceeds bound",
        content_length,
    )
    .await
}

fn content_length(head: &str) -> io::Result<usize> {
    let length = head
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .map(|(_, value)| value.trim().parse::<usize>())
        .transpose()
        .map_err(io::Error::other)?;
    match length {
        Some(length) if length <= 65_536 => Ok(length),
        None => Ok(0),
        Some(_) => Err(io::Error::other("probe test body length oversized")),
    }
}

pub fn target(request: &str) -> TestResult<&str> {
    header(request, "x-amz-target")?
        .rsplit('.')
        .next()
        .ok_or_else(|| "probe target missing".into())
}

pub fn header<'a>(request: &'a str, name: &str) -> TestResult<&'a str> {
    request
        .lines()
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.split_once(':'))
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim())
        .ok_or_else(|| format!("probe header {name} missing").into())
}

pub fn response(request: &str) -> TestResult<(u16, &'static str)> {
    match target(request)? {
        "ListParents0" => Ok((200, ITEMS)),
        "ListParents1" => Ok((200, r#"{"Items":[]}"#)),
        "ListParents2" => Ok((400, UNSUPPORTED)),
        "ListParents3" => Ok((200, "malformed JSON")),
        "ListChildren" => Ok((
            200,
            r#"{"Items":[{"Id":"child"}],"NextToken":"do-not-fetch"}"#,
        )),
        _ => Err("unexpected probe operation".into()),
    }
}

async fn reply(socket: &mut Socket, status: u16, body: &str) -> TestResult {
    let response = format!(
        "HTTP/1.1 {status} Response\r\nContent-Type: application/x-amz-json-1.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len(),
    );
    socket.write_all(response.as_bytes()).await?;
    socket.shutdown().await?;
    Ok(())
}
