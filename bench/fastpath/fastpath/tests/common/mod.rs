use fastpath::http::{MAX_BODY, MAX_HEAD};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub type ClientTls = (
    Arc<rustls::ClientConfig>,
    rustls::pki_types::ServerName<'static>,
);

#[derive(Clone, Copy)]
pub enum Reply {
    Echo { pad: usize },
    EchoOnce { pad: usize },
    Truncate,
    Raw(fn() -> Vec<u8>),
}

pub const SILENT: Reply = Reply::Raw(Vec::new);

pub fn usize_max_body() -> Vec<u8> {
    format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", usize::MAX).into_bytes()
}

pub fn body_over_the_limit() -> Vec<u8> {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\nxxxx",
        MAX_BODY + 1
    )
    .into_bytes()
}

pub fn endless_head() -> Vec<u8> {
    let mut head = b"HTTP/1.1 200 OK\r\nX-Pad: ".to_vec();
    head.resize(MAX_HEAD + 4096, b'a');
    head
}

pub fn oversized_head() -> Vec<u8> {
    let mut head = b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nX-Pad: ".to_vec();
    head.resize(MAX_HEAD + 4096, b'a');
    head.extend_from_slice(b"\r\n\r\n");
    head
}

async fn hold<S: AsyncReadExt + Unpin>(mut s: S) {
    let mut sink = Vec::new();
    while matches!(s.read_buf(&mut sink).await, Ok(n) if n > 0) {
        sink.clear();
    }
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
        let (pad, last) = match reply {
            Reply::Echo { pad } => (pad, false),
            Reply::EchoOnce { pad } => (pad, true),
            Reply::Truncate => {
                let _ = s
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\nhalf")
                    .await;
                return;
            }
            Reply::Raw(bytes) => {
                let _ = s.write_all(&bytes()).await;
                let _ = s.flush().await;
                return hold(s).await;
            }
        };
        let mut body = [path, b":"].concat();
        body.resize(body.len() + pad, b'x');
        let close = if last { "Connection: close\r\n" } else { "" };
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n{close}\r\n",
            body.len()
        );
        if s.write_all(&[head.as_bytes(), &body].concat())
            .await
            .is_err()
        {
            return;
        }
        if last {
            let _ = s.shutdown().await;
            return;
        }
        buf.clear();
    }
}

pub fn server(reply: Reply, tls: bool) -> (SocketAddr, Option<ClientTls>) {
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

pub fn stranger_tls() -> Option<ClientTls> {
    server(SILENT, true).1
}
