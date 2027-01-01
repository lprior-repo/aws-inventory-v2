use std::io;
use tokio::{io::AsyncWriteExt, net::TcpListener};
use tokio_rustls::TlsAcceptor;

#[path = "../support/loopback_tls.rs"]
mod loopback_tls;
use loopback_tls::Socket;

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub struct Server {
    listener: TcpListener,
    acceptor: TlsAcceptor,
    pub ca: std::path::PathBuf,
    _work: tempfile::TempDir,
}

impl Server {
    pub async fn new() -> TestResult<Self> {
        let work = tempfile::tempdir()?;
        let ca = work.path().join("ca.pem");
        let certificate = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()])?;
        std::fs::write(&ca, certificate.cert.pem())?;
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

    pub async fn serve(
        &self,
        replies: &[(u16, &str)],
        mut done: tokio::sync::oneshot::Receiver<()>,
    ) -> io::Result<Vec<String>> {
        let mut requests = Vec::new();
        for (status, body) in replies {
            let (socket, _) = tokio::select! {
                biased;
                accepted = self.listener.accept() => accepted?,
                _ = &mut done => return Err(io::Error::other(
                    "Cloud Control fixture ended before expected request",
                )),
            };
            let mut resolved_socket = self.acceptor.accept(socket).await?;
            requests.push(request(&mut resolved_socket).await?);
            let response = format!(
                "HTTP/1.1 {status} Response\r\nContent-Type: application/x-amz-json-1.0\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            resolved_socket.write_all(response.as_bytes()).await?;
            resolved_socket.shutdown().await?;
        }
        tokio::select! {
            biased;
            accepted = self.listener.accept() => {
                let _ = accepted?;
                Err(io::Error::other("unexpected Cloud Control request"))
            },
            _ = &mut done => Ok(requests),
        }
    }
}

async fn request(socket: &mut Socket) -> io::Result<String> {
    loopback_tls::read_request(socket, "request head exceeds bound", content_length).await
}

fn content_length(header: &str) -> io::Result<usize> {
    let length = header
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .ok_or_else(|| io::Error::other("missing content length"))?
        .1
        .trim()
        .parse::<usize>()
        .map_err(io::Error::other)?;
    if length > 65_536 {
        return Err(io::Error::other("oversized request body"));
    }
    Ok(length)
}
