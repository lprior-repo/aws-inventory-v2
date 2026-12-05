mod common;

use common::{ClientTls, Reply, SILENT, server, server_with_full_socket};
use fastpath::http::Conn;
use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

const PATIENT: Duration = Duration::from_secs(30);
const BRIEF: Duration = Duration::from_millis(200);
/// Timeout for the full-socket tests: long enough for a slow but working peer.
const CHOKED: Duration = Duration::from_secs(5);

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

async fn get(conn: &mut Conn, seq: u32) -> io::Result<Vec<u8>> {
    conn.wbuf.clear();
    conn.wbuf
        .extend_from_slice(format!("GET /7/{seq} HTTP/1.1\r\n\r\n").as_bytes());
    let (status, body) = conn.roundtrip().await?;
    assert_eq!(status, 200);
    Ok(body.to_vec())
}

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
fn keep_alive_survives_many_large_round_trips() {
    for tls in [false, true] {
        let (addr, tls) = server(Reply::Echo { pad: 3 << 20 }, tls);
        block_on(async {
            let mut conn = connect(addr, tls, PATIENT).await.unwrap();
            for seq in 1..=40 {
                let body = get(&mut conn, seq).await.unwrap();
                assert_eq!(body.len(), format!("7/{seq}:").len() + (3 << 20));
                assert!(body.starts_with(format!("7/{seq}:").as_bytes()));
            }
        });
    }
}

/// The peer's socket is full when the last records of a 3 MiB response are produced. Those
/// records must still reach the client: the peer has to flush them, not leave them in rustls.
#[test]
fn a_large_tls_response_arrives_whole_through_a_full_socket() {
    let (addr, tls) = server_with_full_socket(Reply::Echo { pad: 3 << 20 });
    block_on(async {
        let mut conn = connect(addr, tls, CHOKED).await.unwrap();
        for seq in 1..=3 {
            let body = get(&mut conn, seq).await.unwrap();
            assert_eq!(body.len(), format!("7/{seq}:").len() + (3 << 20));
        }
    });
}

/// The same hazard on the way out: a request that fills the socket must be flushed, or its
/// last records wait in rustls while the client waits for a response.
#[test]
fn a_large_tls_request_is_sent_whole_through_a_full_socket() {
    let (addr, tls) = server_with_full_socket(Reply::Echo { pad: 10 });
    block_on(async {
        let mut conn = connect(addr, tls, CHOKED).await.unwrap();
        conn.wbuf.clear();
        conn.wbuf.extend_from_slice(b"GET /7/1 HTTP/1.1\r\nX-Pad: ");
        conn.wbuf.resize(conn.wbuf.len() + (8 << 20), b'a');
        conn.wbuf.extend_from_slice(b"\r\n\r\n");
        let (status, body) = conn.roundtrip().await.unwrap();
        assert_eq!(status, 200);
        assert!(body.starts_with(b"7/1:"));
    });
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

#[test]
fn chunked_responses_keep_the_connection_alive_whatever_the_piece_size() {
    for tls in [false, true] {
        for gzip in [false, true] {
            for piece in [1, 7, 4096] {
                let pad = 20_000;
                let (addr, tls) = server(Reply::Chunked { pad, piece, gzip }, tls);
                block_on(async {
                    let mut conn = connect(addr, tls, PATIENT).await.unwrap();
                    for seq in 1..=5 {
                        let body = get(&mut conn, seq).await.unwrap();
                        let head = format!("7/{seq}:");
                        assert_eq!(body.len(), head.len() + pad, "piece {piece} gzip {gzip}");
                        assert!(body.starts_with(head.as_bytes()));
                        assert!(body.ends_with(b"xx"));
                    }
                });
            }
        }
    }
}

#[test]
fn a_chunk_past_the_body_limit_is_rejected_before_its_payload() {
    let err = brief_failure(Reply::Raw(common::chunk_over_the_limit), false);
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    assert!(err.to_string().contains("too large"), "{err}");
}

#[test]
fn requests_carry_the_unsigned_user_agent_and_gzip_offer() {
    let (addr, _) = server(Reply::EchoHead, false);
    block_on(async {
        let mut conn = connect(addr, None, PATIENT).await.unwrap();
        let head = get(&mut conn, 1).await.unwrap();
        let text = String::from_utf8(head).unwrap();
        assert!(text.contains("user-agent: fastsweep/"), "{text}");
        assert!(text.contains("accept-encoding: gzip\r\n"), "{text}");
        assert!(text.starts_with("GET /7/1 HTTP/1.1\r\n"), "{text}");
        conn.set_accept_gzip(false);
        let head = String::from_utf8(get(&mut conn, 2).await.unwrap()).unwrap();
        assert!(head.contains("user-agent: fastsweep/"), "{head}");
        assert!(!head.contains("accept-encoding"), "{head}");
        assert!(head.starts_with("GET /7/2 HTTP/1.1\r\n"), "{head}");
    });
}

#[test]
fn response_metadata_is_exposed_after_a_roundtrip() {
    let (addr, _) = server(Reply::Raw(common::metadata_response), false);
    block_on(async {
        let mut conn = connect(addr, None, PATIENT).await.unwrap();
        conn.wbuf.extend_from_slice(b"GET /m HTTP/1.1\r\n\r\n");
        let (status, body) = conn.roundtrip().await.unwrap();
        assert_eq!((status, body.len()), (400, 0));
        let meta = conn.response_meta();
        assert_eq!(meta.error_type(), Some("ThrottlingException"));
        assert_eq!(meta.request_id(), Some("4d2-1"));
        assert_eq!(meta.retry_after(), Some(3));
        assert_eq!(meta.content_encoding(), None);
    });
}

#[test]
fn an_idle_connection_gives_back_the_buffer_of_a_large_response() {
    let (addr, _) = server(Reply::Echo { pad: 3 << 20 }, false);
    block_on(async {
        let mut conn = connect(addr, None, PATIENT).await.unwrap();
        let body = get(&mut conn, 1).await.unwrap();
        assert_eq!(body.len(), 3 << 20 | 4);
        assert!(conn.read_buffer_capacity() > 1 << 20);
        conn.trim();
        assert!(conn.read_buffer_capacity() <= 256 << 10);
        let body = get(&mut conn, 2).await.unwrap();
        assert!(body.starts_with(b"7/2:"));
    });
}

/// A plain-TCP peer that reads one request, then writes each piece after its pause.
fn trickling_peer(pieces: Vec<(&'static [u8], Duration)>) -> SocketAddr {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        let Ok((mut sock, _)) = listener.accept() else {
            return;
        };
        let mut req = Vec::new();
        let mut one = [0u8; 1];
        while !req.ends_with(b"\r\n\r\n") {
            if sock.read(&mut one).unwrap_or(0) == 0 {
                return;
            }
            req.push(one[0]);
        }
        for (bytes, pause) in pieces {
            std::thread::sleep(pause);
            if sock.write_all(bytes).and_then(|()| sock.flush()).is_err() {
                return;
            }
        }
        // Keep the socket open a while so the client, not EOF, decides how the exchange ends.
        std::thread::sleep(Duration::from_secs(3));
    });
    addr
}

#[test]
fn interim_100_is_skipped_and_a_204_without_length_has_no_body() {
    let (addr, _) = server(
        Reply::Raw(|| {
            b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".to_vec()
        }),
        false,
    );
    let body = block_on(async {
        let mut conn = connect(addr, None, PATIENT).await?;
        get(&mut conn, 1).await
    })
    .unwrap();
    assert_eq!(body, b"ok");

    let (addr, _) = server(
        Reply::Raw(|| b"HTTP/1.1 204 No Content\r\nDate: x\r\n\r\n".to_vec()),
        false,
    );
    let (status, body) = block_on(async {
        let mut conn = connect(addr, None, PATIENT).await?;
        conn.wbuf.clear();
        conn.wbuf
            .extend_from_slice(b"GET / HTTP/1.1\r\nHost: t\r\n\r\n");
        let (status, body) = conn.roundtrip().await?;
        Ok::<_, io::Error>((status, body.to_vec()))
    })
    .unwrap();
    assert_eq!((status, body.len()), (204, 0));
}

#[test]
fn a_slow_body_that_keeps_flowing_is_not_timed_out() {
    // Each wait for bytes is half the timeout (wide margin for virtualized CI timers); the
    // whole body takes about 2x the timeout, so only an idle timeout lets it through.
    let head: &'static [u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\n";
    let addr = trickling_peer(vec![
        (head, Duration::from_millis(0)),
        (b"ab", Duration::from_millis(250)),
        (b"cd", Duration::from_millis(250)),
        (b"ef", Duration::from_millis(250)),
        (b"gh", Duration::from_millis(250)),
    ]);
    let body = block_on(async {
        let mut conn = connect(addr, None, Duration::from_millis(500)).await?;
        get(&mut conn, 1).await
    })
    .unwrap();
    assert_eq!(body, b"abcdefgh");
}

#[test]
fn a_stalled_body_times_out_and_so_does_a_steady_trickle_past_the_hard_cap() {
    let head: &'static [u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\n";
    // Stalls longer than the timeout after the first bytes.
    let addr = trickling_peer(vec![
        (head, Duration::from_millis(0)),
        (b"ab", Duration::from_millis(0)),
        (b"cd", Duration::from_millis(600)),
    ]);
    let err = block_on(async {
        let mut conn = connect(addr, None, Duration::from_millis(150)).await?;
        get(&mut conn, 1).await
    })
    .err()
    .unwrap();
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);

    // Bytes keep arriving every 60 ms, but the exchange passes the 5x cap (5 x 100 ms).
    let started = Instant::now();
    let long_head: &'static [u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 40\r\n\r\n";
    let mut pieces: Vec<(&'static [u8], Duration)> = vec![(long_head, Duration::from_millis(0))];
    pieces.extend(std::iter::repeat_n(
        (&b"x"[..], Duration::from_millis(60)),
        40,
    ));
    let addr = trickling_peer(pieces);
    let err = block_on(async {
        let mut conn = connect(addr, None, Duration::from_millis(100)).await?;
        get(&mut conn, 1).await
    })
    .err()
    .unwrap();
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "hard cap not applied"
    );
}
