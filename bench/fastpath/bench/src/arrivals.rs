//! Bounded loopback quota experiment using the generated Resource Explorer
//! encoder, signer, HTTP client, decoder and fixed fixtures. No AWS access.
//! Optional authorized trace is one offset_ms<TAB>views|resources per chain.
mod server;
use super::{Fast, Op};
use fastpath::http::Conn;
use server::Service;
use std::{io::Read, sync::Arc, time::Duration};
use tokio::{
    net::TcpListener,
    sync::Semaphore,
    task::JoinSet,
    time::{Instant, sleep_until, timeout},
};

const LIMIT: usize = 64;
const ACTIVE: usize = 4;
const ITEMS: usize = 16;
const MAX_RESPONSE: usize = 64 << 10;
const RETRIES: usize = 256;

fn parse_trace(text: &str) -> Vec<(u64, Op)> {
    let mut plan = Vec::new();
    for line in text.lines() {
        let (offset, name) = line.split_once('\t').expect("offset_ms<TAB>operation");
        let offset = offset.parse::<u64>().expect("unsigned milliseconds");
        assert!(
            plan.len() < LIMIT && offset <= 10_000,
            "trace exceeds 64 chains or 10s"
        );
        assert!(
            plan.last().is_none_or(|&(prev, _)| prev <= offset),
            "unordered arrivals"
        );
        plan.push((offset, Op::parse(name)));
    }
    assert!(!plan.is_empty(), "empty trace");
    plan
}

fn read_file(path: &str) -> std::io::Result<String> {
    use std::io::{Error, ErrorKind};
    let validate = |metadata: std::fs::Metadata| {
        if !metadata.is_file() || !(1..=4096).contains(&metadata.len()) {
            Err(Error::new(
                ErrorKind::InvalidInput,
                "expected a regular trace file of 1..=4096 bytes",
            ))
        } else {
            Ok(metadata.len())
        }
    };
    validate(std::fs::metadata(path)?)?;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // A file replaced with a FIFO between stat and open must not block.
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY);
    }
    let file = options.open(path)?;
    let len = validate(file.metadata()?)?;
    let mut input = String::new();
    let actual = file.take(4097).read_to_string(&mut input)?;
    if actual as u64 != len {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "trace length changed while reading",
        ));
    }
    Ok(input)
}

async fn read_trace(path: String) -> std::io::Result<String> {
    // Keep even a stalled filesystem outside the runtime's blocking pool.
    // A timeout ends this command without waiting for a blocked open/read.
    let (sender, receiver) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = sender.send(read_file(&path));
    });
    timeout(Duration::from_secs(3), receiver)
        .await
        .expect("trace read timeout")
        .expect("trace reader stopped")
}

pub(super) async fn run(args: &[String]) {
    assert!(
        args.len() <= 1,
        "usage: bench arrivals [authorized-trace.tsv]"
    );
    let path = args.first();
    let plan = if let Some(path) = path {
        parse_trace(&read_trace(path.clone()).await.expect("invalid trace"))
    } else {
        (0..16)
            .map(|i| {
                (
                    (i / 4) * 25,
                    if i % 2 == 0 { Op::Views } else { Op::Resources },
                )
            })
            .collect()
    };
    let mut results = Vec::new();
    for scheduled in [false, true] {
        let stats = timeout(Duration::from_secs(30), measure(&plan, scheduled))
            .await
            .expect("arrival starvation");
        results.push((scheduled, stats));
    }
    assert_eq!(results[0].1.bytes, results[1].1.bytes, "unequal page bytes");
    for (scheduled, stats) in results {
        println!(
            "{}",
            serde_json::json!({
                "transport": "http-loopback",
                "source": if path.is_some() { "trace" } else { "synthetic" },
                "mode": if scheduled { "scheduled" } else { "closed" },
                "offered_chains": plan.len(),
                "admitted_chains": stats.admitted,
                "completed_chains": stats.completed,
                "attempts": stats.attempts,
                "throttled": stats.throttled,
                "retried": stats.retried,
                "retry_after_seconds": stats.retry_seconds,
                "jitter_us": stats.jitter_us,
                "pages": stats.pages,
                "response_bytes": stats.bytes,
                "elapsed_us": stats.wall_us,
                "max_due_to_admission_us": stats.max_admission_us,
                "max_due_to_ack_us": stats.max_ack_us
            })
        );
    }
}

#[derive(Default)]
struct Counts {
    admitted: usize,
    completed: usize,
    attempts: usize,
    throttled: usize,
    retried: usize,
    retry_seconds: u64,
    jitter_us: u64,
    pages: usize,
    bytes: usize,
    wall_us: u128,
    max_admission_us: u128,
    max_ack_us: u128,
}

impl Counts {
    fn complete(&self, offered: usize) -> bool {
        self.admitted == offered
            && self.completed == offered
            && self.pages == offered * fixtures::PAGES
            && self.retried == self.throttled
            && self.attempts == self.pages + self.retried
    }
}

async fn fetch(mut conn: Conn, host: String, id: usize, op: Op) -> Counts {
    let mut client = Fast::new(None, host, false);
    let mut counts = Counts::default();
    for page in 0..fixtures::PAGES {
        let mut retries = 0;
        loop {
            counts.attempts += 1;
            if retries > 0 {
                counts.retried += 1;
            }
            client.prepare(op, ITEMS as i64, &mut conn.wbuf);
            let (status, body) = conn.roundtrip().await.expect("HTTP roundtrip");
            assert!(body.len() <= MAX_RESPONSE, "response byte cap");
            counts.bytes += body.len();
            if status == 429 {
                assert!(body.is_empty(), "unexpected throttle body");
                let seconds = conn
                    .response_meta()
                    .retry_after()
                    .expect("missing numeric Retry-After");
                assert!(seconds <= 1, "unexpected Retry-After");
                counts.throttled += 1;
                counts.retry_seconds += seconds;
                retries += 1;
                assert!(retries <= RETRIES, "retry bound exhausted");
                let jitter_us = 1_000 + ((id * 487 + page * 773 + retries * 1259) % 3001) as u64;
                counts.jitter_us += jitter_us;
                sleep_until(
                    Instant::now()
                        + Duration::from_secs(seconds)
                        + Duration::from_micros(jitter_us),
                )
                .await;
                continue;
            }
            assert_eq!(status, 200, "unexpected HTTP status");
            let result = Fast::decode(
                op,
                body,
                &mut client.copy,
                &mut client.token,
                &client.prefix,
            );
            assert_eq!(result.rows, ITEMS as u32, "missing items");
            assert_eq!(
                result.has_token,
                page + 1 < fixtures::PAGES,
                "premature or missing terminal"
            );
            if result.has_token {
                assert_eq!(
                    client.token,
                    fixtures::token(op.name(), ITEMS, page + 1).as_bytes(),
                    "invalid continuation token"
                );
            }
            client.copy.reset();
            counts.pages += 1;
            break;
        }
    }
    counts
}

async fn measure(plan: &[(u64, Op)], scheduled: bool) -> Counts {
    assert!(!plan.is_empty() && plan.len() <= LIMIT);
    let service = Arc::new(Service::new());
    let permits = Arc::new(Semaphore::new(ACTIVE));
    let mut jobs = JoinSet::new();
    let start = Instant::now();
    for (id, &(offset, op)) in plan.iter().enumerate() {
        // Closed loop blocks the producer. Scheduled offers never wait on
        // previous acknowledgements and at most LIMIT tasks can be pending.
        let early = if scheduled {
            None
        } else {
            Some(permits.clone().acquire_owned().await.unwrap())
        };
        let due = if scheduled {
            start + Duration::from_millis(offset)
        } else {
            Instant::now()
        };
        let permits = permits.clone();
        let service = service.clone();
        jobs.spawn(async move {
            if due > Instant::now() {
                sleep_until(due).await;
            }
            let _permit = match early {
                Some(p) => p,
                None => permits.acquire_owned().await.unwrap(),
            };
            let admitted = due.elapsed().as_micros();
            let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
                .await
                .unwrap();
            let address = listener.local_addr().unwrap();
            let conn = Conn::connect(address, Duration::from_secs(3))
                .await
                .expect("loopback connect");
            let (socket, _) = listener.accept().await.unwrap();
            drop(listener);
            socket.set_nodelay(true).unwrap();
            // Joining both sides keeps cancellation, sockets and response
            // memory within the chain permit, even on timeout.
            let (mut counts, sent) = tokio::join!(
                fetch(conn, address.to_string(), id, op),
                service.serve(socket, id, op)
            );
            assert_eq!(counts.pages, sent.pages);
            assert_eq!(counts.bytes, sent.bytes);
            assert_eq!(counts.throttled, sent.throttled);
            assert_eq!(counts.retry_seconds, sent.retry_seconds);
            assert_eq!(counts.retry_seconds, u64::from(id == 0));
            counts.admitted = 1;
            counts.max_admission_us = admitted;
            counts.completed = 1;
            counts.max_ack_us = due.elapsed().as_micros();
            counts
        });
    }
    let mut sum = Counts::default();
    while let Some(outcome) = jobs.join_next().await {
        let c = outcome.expect("arrival failed");
        assert!(c.complete(1), "incomplete chain");
        sum.admitted += c.admitted;
        sum.completed += c.completed;
        sum.attempts += c.attempts;
        sum.throttled += c.throttled;
        sum.retried += c.retried;
        sum.retry_seconds += c.retry_seconds;
        sum.jitter_us += c.jitter_us;
        sum.pages += c.pages;
        sum.bytes += c.bytes;
        sum.max_admission_us = sum.max_admission_us.max(c.max_admission_us);
        sum.max_ack_us = sum.max_ack_us.max(c.max_ack_us);
    }
    sum.wall_us = start.elapsed().as_micros();
    assert!(sum.complete(plan.len()), "incomplete arrival ledger");
    sum
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn both_modes_account_for_all_chains_and_retries() {
        let plan = parse_trace("0\tviews\n0\tviews\n1\tresources\n2\tresources\n2\tviews");
        for scheduled in [true, false] {
            let mut counts = measure(&plan, scheduled).await;
            assert!(counts.throttled > 0 && counts.complete(5));
            assert_eq!(counts.retry_seconds, 1);
            assert!(counts.wall_us >= 1_000_000);
            assert!(
                (1000 * counts.retried as u64..=4000 * counts.retried as u64)
                    .contains(&counts.jitter_us)
            );
            assert!(!counts.complete(6));
            counts.retried -= 1;
            assert!(!counts.complete(5));
            counts.retried += 1;
            counts.pages -= 1;
            assert!(!counts.complete(5));
        }
    }

    async fn bad_response(status: &str, body: &str) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
            .await
            .unwrap();
        let address = listener.local_addr().unwrap();
        let conn = Conn::connect(address, Duration::from_secs(3))
            .await
            .unwrap();
        let (mut socket, _) = listener.accept().await.unwrap();
        let reply = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        let responder = async {
            let mut buf = [0; 8192];
            let mut used = 0;
            while !buf[..used].ends_with(br#"{"MaxResults":16}"#) {
                let n = socket.read(&mut buf[used..]).await.unwrap();
                assert!(n > 0);
                used += n;
            }
            socket.write_all(reply.as_bytes()).await.unwrap();
            socket.shutdown().await.unwrap();
        };
        tokio::join!(fetch(conn, address.to_string(), 0, Op::Views), responder);
    }

    #[tokio::test]
    #[should_panic(expected = "missing numeric Retry-After")]
    async fn rejects_malformed_retry_after() {
        bad_response("429 Too Many Requests\r\nRetry-After: invalid", "").await;
    }

    #[tokio::test]
    #[should_panic(expected = "invalid continuation token")]
    async fn rejects_wrong_continuation() {
        let body = fixtures::list_views(ITEMS, 0).replace("p1.ListViews.", "p2.ListViews.");
        bad_response("200 OK", &body).await;
    }

    #[tokio::test]
    #[should_panic(expected = "usage: bench arrivals")]
    async fn rejects_trailing_arguments() {
        run(&["trace.tsv".into(), "extra".into()]).await;
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn rejects_fifo_without_waiting_for_writer() {
        let dir = std::env::temp_dir().join(format!("bench-arrivals-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let fifo = dir.join("trace");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success()
        );
        let result = read_trace(fifo.to_str().unwrap().to_owned()).await;
        std::fs::remove_file(fifo).unwrap();
        std::fs::remove_dir(dir).unwrap();
        assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::InvalidInput);
    }

    #[test]
    fn rejects_bad_schedules() {
        for text in ["", "10\tviews\n5\tviews", "0\tunknown", "10001\tviews"] {
            assert!(std::panic::catch_unwind(|| parse_trace(text)).is_err());
        }
    }

    #[test]
    #[should_panic(expected = "trace exceeds")]
    fn rejects_unbounded_trace() {
        parse_trace(&"0\tviews\n".repeat(LIMIT + 1));
    }
}
