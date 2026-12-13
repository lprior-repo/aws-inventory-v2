//! A loopback EC2 Query peer. A test can hold several independent requests
//! open before replying, proving concurrency without timing a mock service.
use aws_config::{BehaviorVersion, Region, retry::RetryConfig};
use aws_sdk_ec2::{Client, config::Credentials};
use std::{io, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    time::timeout,
};

pub struct Peer(TcpListener);

pub struct Pending {
    socket: TcpStream,
    pub body: String,
}

const DEADLINE: Duration = Duration::from_secs(10);

pub async fn start() -> io::Result<(Client, Peer)> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let config = aws_config::defaults(BehaviorVersion::latest())
        .region(Region::new("us-east-1"))
        .credentials_provider(Credentials::new("test", "test", None, None, "fixture"))
        .retry_config(RetryConfig::standard().with_max_attempts(1))
        .load()
        .await;
    let api = Client::from_conf(
        aws_sdk_ec2::config::Builder::from(&config)
            .endpoint_url(format!("http://{}", listener.local_addr()?))
            .build(),
    );
    Ok((api, Peer(listener)))
}

// An unexpected extra request would otherwise wait forever for a response.
pub async fn finish<T>(job: tokio::task::JoinHandle<T>) -> Result<T, Box<dyn std::error::Error>> {
    Ok(timeout(DEADLINE, job).await??)
}

impl Peer {
    pub async fn next(&mut self) -> io::Result<Pending> {
        timeout(DEADLINE, self.receive()).await?
    }

    async fn receive(&self) -> io::Result<Pending> {
        let (socket, _) = self.0.accept().await?;
        let mut stream = BufReader::new(socket.take(64 * 1024));
        let mut length = None;
        let mut line = String::new();
        loop {
            line.clear();
            if stream.read_line(&mut line).await? == 0 {
                return Err(io::Error::other("truncated EC2 request"));
            }
            if line == "\r\n" {
                break;
            }
            if let Some((name, value)) = line.split_once(':')
                && name.eq_ignore_ascii_case("Content-Length")
            {
                length = value.trim().parse::<u16>().ok();
            }
        }
        let size = length.ok_or_else(|| io::Error::other("missing or invalid Content-Length"))?;
        let mut body = vec![0; usize::from(size)];
        stream.read_exact(&mut body).await?;
        Ok(Pending {
            socket: stream.into_inner().into_inner(),
            body: String::from_utf8(body).map_err(io::Error::other)?,
        })
    }
}

impl Pending {
    pub async fn respond(mut self, xml: &str) -> io::Result<()> {
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{xml}",
            xml.len()
        );
        timeout(DEADLINE, self.socket.write_all(response.as_bytes())).await?
    }
}
