use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::TcpStream;

pub const MAX_HEAD: usize = 64 << 10;
pub const MAX_BODY: usize = 64 << 20;
const READ_CHUNK: usize = 32 << 10;

pub enum Stream {
    Plain(TcpStream),
    Tls(Box<tokio_rustls::client::TlsStream<TcpStream>>),
}

impl AsyncRead for Stream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_read(cx, buf),
            Stream::Tls(s) => Pin::new(s.as_mut()).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Stream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_write(cx, buf),
            Stream::Tls(s) => Pin::new(s.as_mut()).poll_write(cx, buf),
        }
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_flush(cx),
            Stream::Tls(s) => Pin::new(s.as_mut()).poll_flush(cx),
        }
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_shutdown(cx),
            Stream::Tls(s) => Pin::new(s.as_mut()).poll_shutdown(cx),
        }
    }
}

pub fn tls_config(
    roots: rustls::RootCertStore,
) -> Result<Arc<rustls::ClientConfig>, rustls::Error> {
    let mut cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_root_certificates(roots)
    .with_no_client_auth();
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(cfg))
}

fn invalid(msg: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

fn reserve(buf: &mut Vec<u8>, extra: usize) -> io::Result<()> {
    buf.try_reserve(extra)
        .map_err(|_| io::ErrorKind::OutOfMemory.into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Head {
    status: u16,
    len: usize,
    body: usize,
    close: bool,
}

fn lists(list: &[u8], token: &[u8]) -> bool {
    list.split(|&b| b == b',')
        .any(|item| item.trim_ascii().eq_ignore_ascii_case(token))
}

impl Head {
    fn end(self) -> usize {
        self.len.saturating_add(self.body)
    }

    fn body_of(self, buf: &[u8]) -> io::Result<&[u8]> {
        buf.get(self.len..self.end())
            .ok_or_else(|| invalid("response shorter than its Content-Length"))
    }
}

fn parse_head(buf: &[u8]) -> io::Result<Option<Head>> {
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut resp = httparse::Response::new(&mut headers);
    let parsed = resp
        .parse(buf)
        .map_err(|_| invalid("malformed HTTP response"))?;
    let httparse::Status::Complete(len) = parsed else {
        return if buf.len() > MAX_HEAD {
            Err(invalid("response head too large"))
        } else {
            Ok(None)
        };
    };
    if len > MAX_HEAD {
        return Err(invalid("response head too large"));
    }
    let mut body = None;
    let (mut close, mut keep_alive) = (false, false);
    for h in resp.headers.iter() {
        if h.name.eq_ignore_ascii_case("content-length") {
            body = std::str::from_utf8(h.value)
                .ok()
                .and_then(|v| v.trim().parse::<usize>().ok());
        } else if h.name.eq_ignore_ascii_case("transfer-encoding") {
            return Err(invalid("chunked responses are not supported"));
        } else if h.name.eq_ignore_ascii_case("connection") {
            close |= lists(h.value, b"close");
            keep_alive |= lists(h.value, b"keep-alive");
        }
    }
    let body = body.ok_or_else(|| invalid("missing content-length"))?;
    if body > MAX_BODY {
        return Err(invalid("response body too large"));
    }
    Ok(Some(Head {
        status: resp.code.unwrap_or(0),
        len,
        body,
        close: close || (resp.version == Some(0) && !keep_alive),
    }))
}

async fn deadline<T>(limit: Duration, work: impl Future<Output = io::Result<T>>) -> io::Result<T> {
    tokio::time::timeout(limit, work)
        .await
        .unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
}

struct Peer {
    addr: std::net::SocketAddr,
    tls: Option<(
        rustls::pki_types::ServerName<'static>,
        Arc<rustls::ClientConfig>,
    )>,
}

impl Peer {
    async fn open(&self, limit: Duration) -> io::Result<Stream> {
        deadline(limit, async {
            let tcp = TcpStream::connect(self.addr).await?;
            tcp.set_nodelay(true)?;
            let Some((name, cfg)) = &self.tls else {
                return Ok(Stream::Plain(tcp));
            };
            let tls = tokio_rustls::TlsConnector::from(cfg.clone())
                .connect(name.clone(), tcp)
                .await?;
            Ok(Stream::Tls(Box::new(tls)))
        })
        .await
    }
}

pub struct Conn {
    stream: Stream,
    peer: Peer,
    timeout: Duration,
    stale: bool,
    rbuf: Vec<u8>,
    pub wbuf: Vec<u8>,
}

impl Conn {
    pub async fn connect(addr: std::net::SocketAddr, timeout: Duration) -> io::Result<Self> {
        Self::open(Peer { addr, tls: None }, timeout).await
    }

    pub async fn connect_tls(
        addr: std::net::SocketAddr,
        name: rustls::pki_types::ServerName<'static>,
        cfg: Arc<rustls::ClientConfig>,
        timeout: Duration,
    ) -> io::Result<Self> {
        let tls = Some((name, cfg));
        Self::open(Peer { addr, tls }, timeout).await
    }

    async fn open(peer: Peer, timeout: Duration) -> io::Result<Self> {
        Ok(Self {
            stream: peer.open(timeout).await?,
            peer,
            timeout,
            stale: false,
            rbuf: Vec::with_capacity(256 * 1024),
            wbuf: Vec::with_capacity(4096),
        })
    }

    pub async fn roundtrip(&mut self) -> io::Result<(u16, &[u8])> {
        if self.stale {
            self.stream = self.peer.open(self.timeout).await?;
            self.stale = false;
        }
        let head = deadline(self.timeout, self.exchange()).await?;
        self.stale = head.close;
        Ok((head.status, head.body_of(&self.rbuf)?))
    }

    async fn exchange(&mut self) -> io::Result<Head> {
        self.stream.write_all(&self.wbuf).await?;
        self.rbuf.clear();
        let head = loop {
            self.fill(READ_CHUNK).await?;
            if let Some(head) = parse_head(&self.rbuf)? {
                break head;
            }
        };
        while self.rbuf.len() < head.end() {
            self.fill(head.end().saturating_sub(self.rbuf.len()))
                .await?;
        }
        Ok(head)
    }

    async fn fill(&mut self, want: usize) -> io::Result<()> {
        reserve(&mut self.rbuf, want)?;
        match self.stream.read_buf(&mut self.rbuf).await? {
            0 => Err(io::ErrorKind::UnexpectedEof.into()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closes(head: &str) -> bool {
        parse_head(head.as_bytes()).unwrap().unwrap().close
    }

    #[test]
    fn a_response_says_whether_the_connection_survives_it() {
        assert!(!closes("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n"));
        assert!(closes(
            "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        ));
        assert!(closes(
            "HTTP/1.1 200 OK\r\nconnection: Upgrade , CLOSE\r\nContent-Length: 0\r\n\r\n"
        ));
        assert!(!closes(
            "HTTP/1.1 200 OK\r\nConnection: keep-alive\r\nContent-Length: 0\r\n\r\n"
        ));
        assert!(!closes(
            "HTTP/1.1 200 OK\r\nConnection: closed\r\nContent-Length: 0\r\n\r\n"
        ));
        assert!(closes("HTTP/1.0 200 OK\r\nContent-Length: 0\r\n\r\n"));
        assert!(!closes(
            "HTTP/1.0 200 OK\r\nConnection: Keep-Alive\r\nContent-Length: 0\r\n\r\n"
        ));
        for head in [
            "HTTP/1.1 200 OK\r\nConnection: keep-alive, close\r\nContent-Length: 0\r\n\r\n",
            "HTTP/1.1 200 OK\r\nConnection: close\r\nConnection: keep-alive\r\nContent-Length: 0\r\n\r\n",
            "HTTP/1.0 200 OK\r\nConnection: keep-alive\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
        ] {
            assert!(closes(head), "{head:?}");
        }
    }

    fn padded_head(len: usize) -> Vec<u8> {
        let mut head = b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nX-Pad: ".to_vec();
        head.resize(len - 4, b'a');
        head.extend_from_slice(b"\r\n\r\n");
        head
    }

    #[test]
    fn a_complete_head_is_held_to_the_same_limit_as_an_unfinished_one() {
        let largest = parse_head(&padded_head(MAX_HEAD)).unwrap().unwrap();
        assert_eq!(largest.len, MAX_HEAD);
        let err = parse_head(&padded_head(MAX_HEAD + 1)).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert!(err.to_string().contains("too large"), "{err}");
    }
}
