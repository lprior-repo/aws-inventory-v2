//! The io_uring driver against a local keep-alive server: every request gets
//! its own response back, on many threads at once, across ring sizes, body
//! sizes and TLS, and a dying peer is an error rather than a hang or a crash.
#![cfg(target_os = "linux")]

use fastpath::uring::{Handler, run};
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// What the server does with each request `GET /<conn>/<seq>`.
#[derive(Clone, Copy)]
enum Reply {
    /// `<conn>/<seq>:` followed by `pad` filler bytes.
    Echo { pad: usize },
    /// Promise a body, send half of it, close.
    Truncate,
}

async fn serve<S: AsyncReadExt + AsyncWriteExt + Unpin>(mut s: S, reply: Reply) {
    let mut buf = Vec::new();
    loop {
        while !buf.ends_with(b"\r\n\r\n") {
            match s.read_buf(&mut buf).await {
                Ok(n) if n > 0 => {}
                _ => return,
            }
        }
        let path = buf[5..].split(|&b| b == b' ').next().unwrap_or_default();
        let mut body = [path, b":"].concat();
        let out = match reply {
            Reply::Echo { pad } => {
                body.resize(body.len() + pad, b'x');
                [
                    format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes(),
                    &body,
                ]
                .concat()
            }
            Reply::Truncate => {
                let _ = s
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\nhalf")
                    .await;
                return;
            }
        };
        if s.write_all(&out).await.is_err() {
            return;
        }
        buf.clear();
    }
}

type ClientTls = (
    Arc<rustls::ClientConfig>,
    rustls::pki_types::ServerName<'static>,
);

/// Start the server on its own runtime thread; `tls` also returns the client side.
fn server(reply: Reply, tls: bool) -> (SocketAddr, Option<ClientTls>) {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let (acceptor, client) = if tls {
        let ck = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let key = rustls::pki_types::PrivateKeyDer::Pkcs8(ck.signing_key.serialize_der().into());
        let cfg = rustls::ServerConfig::builder_with_provider(provider.clone())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![ck.cert.der().clone()], key)
            .unwrap();
        let mut roots = rustls::RootCertStore::empty();
        roots.add(ck.cert.der().clone()).unwrap();
        let name = rustls::pki_types::ServerName::try_from("localhost").unwrap();
        (
            Some(tokio_rustls::TlsAcceptor::from(Arc::new(cfg))),
            Some((fastpath::http::tls_config(roots).unwrap(), name)),
        )
    } else {
        (None, None)
    };
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            while let Ok((s, _)) = listener.accept().await {
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    match acceptor {
                        Some(a) => {
                            if let Ok(s) = a.accept(s).await {
                                serve(s, reply).await
                            }
                        }
                        None => serve(s, reply).await,
                    }
                });
            }
        });
    });
    (addr, client)
}

/// Issues `per_conn` requests on each connection and checks each response is
/// the one for the request that connection just sent.
struct Check {
    per_conn: u32,
    pad: usize,
    sent: Vec<u32>,
    answered: Vec<u32>,
}

impl Check {
    fn new(conns: usize, per_conn: u32, pad: usize) -> Self {
        Self {
            per_conn,
            pad,
            sent: vec![0; conns],
            answered: vec![0; conns],
        }
    }

    fn run(
        addr: SocketAddr,
        tls: Option<ClientTls>,
        conns: usize,
        per_conn: u32,
        pad: usize,
    ) -> io::Result<Self> {
        let mut h = Self::new(conns, per_conn, pad);
        run(addr, conns, tls, &mut h, || {})?;
        Ok(h)
    }

    fn assert_all_answered(&self) {
        assert!(self.answered.iter().all(|&n| n == self.per_conn));
    }
}

impl Handler for Check {
    fn request(&mut self, conn: usize, wbuf: &mut Vec<u8>) -> bool {
        if self.sent[conn] == self.per_conn {
            return false;
        }
        self.sent[conn] += 1;
        wbuf.clear();
        wbuf.extend_from_slice(
            format!("GET /{conn}/{} HTTP/1.1\r\n\r\n", self.sent[conn]).as_bytes(),
        );
        true
    }

    fn response(&mut self, conn: usize, status: u16, body: &[u8]) {
        let head = format!("{conn}/{}:", self.sent[conn]);
        assert_eq!(status, 200);
        assert_eq!(body.len(), head.len() + self.pad);
        assert!(body.starts_with(head.as_bytes()));
        assert!(body[head.len()..].iter().all(|&b| b == b'x'));
        self.answered[conn] += 1;
    }
}

#[test]
fn threads_each_get_their_own_responses() {
    let (addr, _) = server(Reply::Echo { pad: 100 }, false);
    let threads: Vec<_> = (0..8)
        .map(|_| std::thread::spawn(move || Check::run(addr, None, 16, 200, 100)))
        .collect();
    for t in threads {
        t.join().unwrap().unwrap().assert_all_answered();
    }
}

#[test]
fn more_connections_than_the_default_ring() {
    // 1500 connections queue more SQEs per submission than monoio's default
    // 1024-entry ring holds.
    let (addr, _) = server(Reply::Echo { pad: 10 }, false);
    Check::run(addr, None, 1500, 3, 10)
        .unwrap()
        .assert_all_answered();
}

#[test]
fn body_larger_than_the_receive_buffer() {
    let (addr, _) = server(Reply::Echo { pad: 3 << 20 }, false);
    Check::run(addr, None, 4, 5, 3 << 20)
        .unwrap()
        .assert_all_answered();
}

#[test]
fn tls_small_and_large_bodies() {
    for pad in [10, 3 << 20] {
        let (addr, tls) = server(Reply::Echo { pad }, true);
        Check::run(addr, tls, 8, 20, pad)
            .unwrap()
            .assert_all_answered();
    }
}

#[test]
fn peer_closing_mid_response_is_an_error() {
    let (addr, _) = server(Reply::Truncate, false);
    let err = Check::run(addr, None, 4, 5, 0).err().unwrap();
    assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
}

#[test]
fn refused_connection_is_an_error() {
    let addr = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap()
    };
    let err = Check::run(addr, None, 4, 5, 0).err().unwrap();
    assert_eq!(err.kind(), io::ErrorKind::ConnectionRefused);
}

#[test]
fn more_connections_than_a_ring_can_hold_is_an_error() {
    let addr = SocketAddr::from(([127, 0, 0, 1], 1));
    let err = Check::run(addr, None, 20_000, 1, 0).err().unwrap();
    assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
}
