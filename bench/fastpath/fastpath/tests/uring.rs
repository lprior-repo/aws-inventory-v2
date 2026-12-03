//! The io_uring driver against a local keep-alive server: every request gets
//! its own response back, on many threads at once, across body sizes and TLS,
//! and a peer that dies, stalls, lies about sizes or presents the wrong
//! certificate is an error rather than a hang or a crash.
#![cfg(target_os = "linux")]

mod common;

use common::{ClientTls, Reply, SILENT, server};
use fastpath::uring::{Handler, run};
use std::io;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

/// Far longer than any healthy step takes, on any host.
const PATIENT: Duration = Duration::from_secs(30);
/// Short enough to wait out in a test.
const BRIEF: Duration = Duration::from_millis(200);

/// Issues `per_conn` requests on each connection and checks each response is
/// the one for the request that connection just sent.
struct Check {
    per_conn: u32,
    pad: usize,
    /// Filler bytes added to each request.
    request_pad: usize,
    sent: Vec<u32>,
    answered: Vec<u32>,
}

impl Check {
    fn new(conns: usize, per_conn: u32, pad: usize) -> Self {
        Self {
            per_conn,
            pad,
            request_pad: 0,
            sent: vec![0; conns],
            answered: vec![0; conns],
        }
    }

    fn drive(
        mut self,
        addr: SocketAddr,
        tls: Option<ClientTls>,
        timeout: Duration,
    ) -> io::Result<Self> {
        run(addr, self.sent.len(), tls, timeout, &mut self, || {})?;
        Ok(self)
    }

    fn run(
        addr: SocketAddr,
        tls: Option<ClientTls>,
        conns: usize,
        per_conn: u32,
        pad: usize,
    ) -> io::Result<Self> {
        Self::new(conns, per_conn, pad).drive(addr, tls, PATIENT)
    }

    fn assert_all_answered(&self) {
        assert!(self.answered.iter().all(|&n| n == self.per_conn));
    }
}

impl Handler for Check {
    // Appends without clearing: the driver hands over an empty buffer.
    fn request(&mut self, conn: usize, wbuf: &mut Vec<u8>) -> bool {
        if self.sent[conn] == self.per_conn {
            return false;
        }
        self.sent[conn] += 1;
        wbuf.extend_from_slice(format!("GET /{conn}/{} HTTP/1.1\r\n", self.sent[conn]).as_bytes());
        if self.request_pad > 0 {
            wbuf.extend_from_slice(b"X-Pad: ");
            wbuf.resize(wbuf.len() + self.request_pad, b'p');
            wbuf.extend_from_slice(b"\r\n");
        }
        wbuf.extend_from_slice(b"\r\n");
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

/// The error of a run that must fail within a few `BRIEF` timeouts.
fn brief_failure(addr: SocketAddr, tls: Option<ClientTls>, check: Check) -> io::Error {
    let started = Instant::now();
    let err = check.drive(addr, tls, BRIEF).err().unwrap();
    assert!(started.elapsed() < PATIENT, "gave up far too late");
    err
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
fn hundreds_of_connections() {
    // Both ends of every connection live in this process, so stay well inside
    // the usual 1024 descriptor limit.
    let (addr, _) = server(Reply::Echo { pad: 10 }, false);
    Check::run(addr, None, 300, 3, 10)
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
fn requests_larger_than_the_send_buffers() {
    // 300 KiB is more than rustls buffers for sending and more than the
    // request buffers start with.
    for tls in [false, true] {
        let (addr, tls) = server(Reply::Echo { pad: 10 }, tls);
        let mut check = Check::new(4, 5, 10);
        check.request_pad = 300 << 10;
        check
            .drive(addr, tls, PATIENT)
            .unwrap()
            .assert_all_answered();
    }
}

#[test]
fn a_peer_that_closes_after_each_response_is_reconnected_to() {
    for tls in [false, true] {
        let (addr, tls) = server(Reply::EchoOnce { pad: 10 }, tls);
        Check::run(addr, tls, 8, 20, 10)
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

#[test]
fn zero_timeout_is_an_error() {
    let (addr, _) = server(Reply::Echo { pad: 0 }, false);
    let err = Check::new(1, 1, 0)
        .drive(addr, None, Duration::ZERO)
        .err()
        .unwrap();
    assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
}

#[test]
fn silent_peer_times_out() {
    let (addr, _) = server(SILENT, false);
    let started = Instant::now();
    let err = brief_failure(addr, None, Check::new(4, 5, 0));
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
    assert!(started.elapsed() >= BRIEF, "gave up before the timeout");
}

#[test]
fn one_silent_connection_times_out_while_the_others_finish() {
    let (addr, _) = server(Reply::StallFirst, false);
    let err = brief_failure(addr, None, Check::new(4, 50, 0));
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
}

#[test]
fn silent_tls_handshake_times_out() {
    // A plain server reads the ClientHello and never answers it.
    let (addr, _) = server(SILENT, false);
    let err = brief_failure(addr, common::stranger_tls(), Check::new(4, 5, 0));
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
}

#[test]
fn absurd_content_length_is_rejected() {
    for head in [common::usize_max_body, common::body_over_the_limit] {
        for tls in [false, true] {
            let (addr, tls) = server(Reply::Raw(head), tls);
            let err = brief_failure(addr, tls, Check::new(4, 5, 0));
            assert_eq!(err.kind(), io::ErrorKind::InvalidData);
            assert!(err.to_string().contains("too large"), "{err}");
        }
    }
}

#[test]
fn head_past_the_limit_is_rejected() {
    for head in [common::endless_head, common::oversized_head] {
        for tls in [false, true] {
            let (addr, tls) = server(Reply::Raw(head), tls);
            let err = brief_failure(addr, tls, Check::new(4, 5, 0));
            assert_eq!(err.kind(), io::ErrorKind::InvalidData);
            assert!(err.to_string().contains("too large"), "{err}");
        }
    }
}

#[test]
fn untrusted_certificate_is_an_error() {
    let (addr, _) = server(Reply::Echo { pad: 0 }, true);
    let err = brief_failure(addr, common::stranger_tls(), Check::new(4, 5, 0));
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
}
