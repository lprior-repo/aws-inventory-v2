//! The Tokio client connection against a local keep-alive server: round trips
//! work over plain TCP and TLS, and a peer that dies, stalls, lies about sizes
//! or presents the wrong certificate is an error rather than a hang or a crash.

mod common;

use common::{ClientTls, Reply, SILENT, server};
use fastpath::http::Conn;
use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

/// Far longer than any healthy step takes, on any host.
const PATIENT: Duration = Duration::from_secs(30);
/// Short enough to wait out in a test.
const BRIEF: Duration = Duration::from_millis(200);

fn block_on<T>(work: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(work)
}

async fn connect(addr: SocketAddr, tls: Option<ClientTls>, timeout: Duration) -> io::Result<Conn> {
    match tls {
        Some((cfg, name)) => Conn::connect_tls(addr, name, cfg, timeout).await,
        None => Conn::connect(addr, timeout).await,
    }
}

/// Connect and send request `seq`, returning the response body.
async fn get(conn: &mut Conn, seq: u32) -> io::Result<Vec<u8>> {
    conn.wbuf.clear();
    conn.wbuf
        .extend_from_slice(format!("GET /7/{seq} HTTP/1.1\r\n\r\n").as_bytes());
    let (status, body) = conn.roundtrip().await?;
    assert_eq!(status, 200);
    Ok(body.to_vec())
}

/// The error of the first round trip, which must fail within a few `BRIEF`
/// timeouts.
fn brief_failure(reply: Reply, tls: bool) -> io::Error {
    let (addr, tls) = server(reply, tls);
    let started = Instant::now();
    let err = block_on(async {
        let mut conn = connect(addr, tls, BRIEF).await?;
        get(&mut conn, 1).await
    })
    .err()
    .unwrap();
    assert!(started.elapsed() < PATIENT, "gave up far too late");
    err
}

#[test]
fn keep_alive_round_trips_small_and_large_bodies() {
    for tls in [false, true] {
        for pad in [10, 3 << 20] {
            let (addr, tls) = server(Reply::Echo { pad }, tls);
            block_on(async {
                let mut conn = connect(addr, tls, PATIENT).await.unwrap();
                for seq in 1..=5 {
                    let body = get(&mut conn, seq).await.unwrap();
                    let head = format!("7/{seq}:");
                    assert_eq!(body.len(), head.len() + pad);
                    assert!(body.starts_with(head.as_bytes()));
                }
            });
        }
    }
}

#[test]
fn absurd_content_length_is_rejected() {
    for head in [common::usize_max_body, common::body_over_the_limit] {
        for tls in [false, true] {
            let err = brief_failure(Reply::Raw(head), tls);
            assert_eq!(err.kind(), io::ErrorKind::InvalidData);
            assert!(err.to_string().contains("too large"), "{err}");
        }
    }
}

#[test]
fn head_past_the_limit_is_rejected() {
    for head in [common::endless_head, common::oversized_head] {
        for tls in [false, true] {
            let err = brief_failure(Reply::Raw(head), tls);
            assert_eq!(err.kind(), io::ErrorKind::InvalidData);
            assert!(err.to_string().contains("too large"), "{err}");
        }
    }
}

#[test]
fn a_peer_that_closes_after_each_response_is_reconnected_to() {
    for tls in [false, true] {
        let (addr, tls) = server(Reply::EchoOnce { pad: 10 }, tls);
        block_on(async {
            let mut conn = connect(addr, tls, PATIENT).await.unwrap();
            for seq in 1..=5 {
                let body = get(&mut conn, seq).await.unwrap();
                assert!(body.starts_with(format!("7/{seq}:").as_bytes()));
            }
        });
    }
}

#[test]
fn peer_closing_mid_response_is_an_error() {
    let err = brief_failure(Reply::Truncate, false);
    assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
}

#[test]
fn silent_peer_times_out() {
    for tls in [false, true] {
        let started = Instant::now();
        let err = brief_failure(SILENT, tls);
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() >= BRIEF, "gave up before the timeout");
    }
}

#[test]
fn silent_tls_handshake_times_out() {
    // A plain server reads the ClientHello and never answers it.
    let (addr, _) = server(SILENT, false);
    let err = block_on(connect(addr, common::stranger_tls(), BRIEF))
        .err()
        .unwrap();
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
}

#[test]
fn untrusted_certificate_is_an_error() {
    let (addr, _) = server(Reply::Echo { pad: 0 }, true);
    let err = block_on(connect(addr, common::stranger_tls(), BRIEF))
        .err()
        .unwrap();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
}
