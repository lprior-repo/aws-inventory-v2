//! Loopback Resource Explorer stand-in. Serves prebuilt, paginated responses
//! keyed by operation, MaxResults and the NextToken page index, over
//! keep-alive HTTP/1.1. Kept as cheap as possible so the client is measured.

mod cache;
mod catalog;
mod faults;
mod reply;
mod request;
mod shard;
mod synth_mode;
mod throttle;

use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;

type Table = HashMap<(u8, usize, usize), Vec<u8>>;

const SIZES: &[usize] = &[1, 16, 100, 1000];

fn op_code(path: &str) -> Option<(u8, &'static str)> {
    match path {
        "/ListViews" => Some((0, "ListViews")),
        "/ListResources" => Some((1, "ListResources")),
        // awsQuery / ec2Query: POST / with the operation in the form body.
        "/" => Some((255, "query")),
        _ => None,
    }
}

/// `Action=Op&...&Key=value` form body: (op code, page size, page index).
fn query_request(body: &[u8]) -> Option<(u8, usize, usize)> {
    let get = |key: &[u8]| -> Option<&[u8]> {
        body.split(|&c| c == b'&')
            .find_map(|kv| kv.strip_prefix(key).and_then(|r| r.strip_prefix(b"=")))
    };
    let op = match get(b"Action")? {
        b"ListRoles" => 2u8,
        b"DescribeInstances" => 3,
        _ => return None,
    };
    let size = get(b"MaxItems")
        .or_else(|| get(b"MaxResults"))
        .and_then(|v| std::str::from_utf8(v).ok()?.parse().ok())
        .unwrap_or(16);
    let page = fixtures::page_of(get(b"Marker").or_else(|| get(b"NextToken")));
    Some((op, size, page))
}

fn number_after(body: &[u8], key: &[u8]) -> Option<usize> {
    let at = memchr::memmem::find(body, key)? + key.len();
    let digits = body[at..].iter().take_while(|c| c.is_ascii_digit());
    Some(digits.fold(0usize, |a, d| a * 10 + (d - b'0') as usize))
}

fn token_in(body: &[u8]) -> Option<&[u8]> {
    let key = b"\"NextToken\":\"";
    let at = memchr::memmem::find(body, key)? + key.len();
    let end = memchr::memchr(b'"', &body[at..])?;
    Some(&body[at..at + end])
}

async fn serve<S: AsyncRead + AsyncWrite + Unpin>(
    mut sock: S,
    table: Arc<Table>,
) -> std::io::Result<()> {
    let mut buf: Vec<u8> = Vec::with_capacity(16 * 1024);
    loop {
        // Read one full request (head + Content-Length body).
        let (code, head, len) = loop {
            if let Some(parsed) = {
                let mut headers = [httparse::EMPTY_HEADER; 32];
                let mut req = httparse::Request::new(&mut headers);
                match req.parse(&buf) {
                    Ok(httparse::Status::Complete(head)) => {
                        let len = req
                            .headers
                            .iter()
                            .find(|h| h.name.eq_ignore_ascii_case("content-length"))
                            .and_then(|h| std::str::from_utf8(h.value).ok()?.trim().parse().ok())
                            .unwrap_or(0usize);
                        Some((req.path.and_then(op_code), head, len))
                    }
                    Ok(httparse::Status::Partial) => None,
                    Err(_) => return Ok(()),
                }
            } {
                break parsed;
            }
            if buf.capacity() - buf.len() < 4096 {
                buf.reserve(16 * 1024);
            }
            if sock.read_buf(&mut buf).await? == 0 {
                return Ok(());
            }
        };
        while buf.len() < head + len {
            if sock.read_buf(&mut buf).await? == 0 {
                return Ok(());
            }
        }
        let body = &buf[head..head + len];
        let response = code.and_then(|(op, _)| {
            if op == 255 {
                let (op, items, page) = query_request(body)?;
                return table.get(&(op, items, page));
            }
            let items = number_after(body, b"\"MaxResults\":").unwrap_or(16);
            let page = fixtures::page_of(token_in(body));
            table.get(&(op, items, page))
        });
        match response {
            Some(bytes) => sock.write_all(bytes).await?,
            None => {
                sock.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
                    .await?
            }
        }
        buf.drain(..head + len);
    }
}

/// `mockserver synth ...` serves synthesized responses for the registry operations. Any
/// other arguments keep the fixed-fixture mode the bench scripts use.
fn main() -> std::io::Result<()> {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.first().map(String::as_str) == Some("synth") {
        if let Err(e) = synth_mode::run(&argv[1..]) {
            eprintln!("mockserver: {e}");
            std::process::exit(2);
        }
        return Ok(());
    }
    legacy_main()
}

fn legacy_main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let addr = args.next().unwrap_or_else(|| "127.0.0.1:18080".into());
    let threads: usize = args.next().and_then(|t| t.parse().ok()).unwrap_or(1);
    let mut table = Table::new();
    for (code, op) in [(0u8, "ListViews"), (1u8, "ListResources")] {
        for &items in SIZES {
            for page in 0..fixtures::PAGES {
                let body = fixtures::body(op, items, page).expect("known op");
                table.insert((code, items, page), fixtures::http_response(&body));
            }
        }
    }
    for (code, op) in [(2u8, "ListRoles"), (3u8, "DescribeInstances")] {
        for &items in SIZES {
            for page in 0..fixtures::PAGES {
                let body = fixtures::xml_body(op, items, page).expect("known op");
                table.insert((code, items, page), fixtures::http_response_xml(&body));
            }
        }
    }
    let table = Arc::new(table);
    // Optional TLS listener: self-signed cert for 127.0.0.1/localhost, PEM written for clients.
    let tls = args.next().map(|tls_addr| {
        let cert_path = args.next().unwrap_or_else(|| "/tmp/mock-cert.pem".into());
        let ck = rcgen::generate_simple_self_signed(vec!["localhost".into(), "127.0.0.1".into()])
            .expect("cert");
        std::fs::write(&cert_path, ck.cert.pem()).expect("write cert");
        let key = rustls::pki_types::PrivateKeyDer::Pkcs8(ck.signing_key.serialize_der().into());
        let mut cfg = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .expect("versions")
        .with_no_client_auth()
        .with_single_cert(vec![ck.cert.der().clone()], key)
        .expect("server cert");
        cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
        (
            tls_addr,
            cert_path,
            tokio_rustls::TlsAcceptor::from(Arc::new(cfg)),
        )
    });
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(threads)
        .enable_all()
        .build()?;
    rt.block_on(async move {
        if let Some((tls_addr, cert_path, acceptor)) = tls {
            let listener = TcpListener::bind(&tls_addr).await?;
            eprintln!("mockserver TLS on {tls_addr}, cert {cert_path}");
            let table = table.clone();
            tokio::spawn(async move {
                while let Ok((sock, _)) = listener.accept().await {
                    let _ = sock.set_nodelay(true);
                    let (acceptor, table) = (acceptor.clone(), table.clone());
                    tokio::spawn(async move {
                        if let Ok(tls) = acceptor.accept(sock).await {
                            let _ = serve(tls, table).await;
                        }
                    });
                }
            });
        }
        let listener = TcpListener::bind(&addr).await?;
        eprintln!("mockserver listening on {addr} ({threads} threads)");
        loop {
            let (sock, _) = listener.accept().await?;
            sock.set_nodelay(true)?;
            let table = table.clone();
            tokio::spawn(async move {
                let _ = serve(sock, table).await;
            });
        }
    })
}
