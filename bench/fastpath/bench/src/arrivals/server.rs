//! Fixed, per-chain HTTP fixture. No external address or data inputs.
use super::{ITEMS, MAX_RESPONSE, Op, RETRIES};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::Mutex,
    time::Instant,
};

const MAX_REQUEST: usize = 8192;

pub(super) struct Service {
    next: Mutex<[Instant; 2]>,
    views: Vec<String>,
    resources: Vec<String>,
}

#[derive(Default)]
pub(super) struct Sent {
    pub pages: usize,
    pub throttled: usize,
    pub bytes: usize,
    pub retry_seconds: u64,
}

impl Service {
    pub fn new() -> Self {
        Self {
            next: Mutex::new([Instant::now(); 2]),
            views: (0..fixtures::PAGES)
                .map(|i| fixtures::list_views(ITEMS, i))
                .collect(),
            resources: (0..fixtures::PAGES)
                .map(|i| fixtures::list_resources(ITEMS, i))
                .collect(),
        }
    }

    // Burst-one quotas shared across all admitted chains of each operation.
    async fn admit(&self, op: Op) -> bool {
        let (index, interval_ms) = match op {
            Op::Views => (0, 5),
            Op::Resources => (1, 10),
        };
        let mut next = self.next.lock().await;
        let now = Instant::now();
        if next[index] > now {
            return false;
        }
        next[index] = now + Duration::from_millis(interval_ms);
        true
    }

    pub async fn serve(&self, mut socket: TcpStream, id: usize, op: Op) -> Sent {
        let mut sent = Sent::default();
        let fixtures = match op {
            Op::Views => &self.views,
            Op::Resources => &self.resources,
        };
        for (page, body) in fixtures.iter().enumerate() {
            assert!(body.len() <= MAX_RESPONSE, "oversized fixture");
            let mut throttles = 0;
            let mut earliest = Instant::now();
            loop {
                read_request(&mut socket, op, page).await;
                assert!(Instant::now() >= earliest, "retried before Retry-After");
                // One nonzero, whole-second backoff on a dependent page per
                // arm. Ordinary subsecond quota collisions use zero + jitter.
                let forced = id == 0 && page == 1 && throttles == 0;
                if !forced && self.admit(op).await {
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    );
                    socket.write_all(reply.as_bytes()).await.expect("page");
                    sent.pages += 1;
                    sent.bytes += body.len();
                    break;
                }
                throttles += 1;
                assert!(throttles <= RETRIES, "server retry bound exhausted");
                let seconds = u64::from(forced);
                let reply = format!(
                    "HTTP/1.1 429 Too Many Requests\r\nRetry-After: {seconds}\r\nContent-Length: 0\r\n\r\n"
                );
                earliest = Instant::now() + Duration::from_secs(seconds);
                socket.write_all(reply.as_bytes()).await.expect("throttle");
                sent.throttled += 1;
                sent.retry_seconds += seconds;
            }
        }
        sent
    }
}

// The generated client never pipelines. Bound the entire request and
// require a single complete Content-Length frame for each attempt.
async fn read_request(socket: &mut TcpStream, op: Op, page: usize) {
    let mut buffer = [0; MAX_REQUEST];
    let mut used = 0;
    let (head, end) = loop {
        let n = socket.read(&mut buffer[used..]).await.expect("request");
        assert!(n > 0, "truncated or oversized request");
        used += n;
        let mut headers = [httparse::EMPTY_HEADER; 32];
        let mut request = httparse::Request::new(&mut headers);
        if let httparse::Status::Complete(head) =
            request.parse(&buffer[..used]).expect("HTTP request")
        {
            assert_eq!(request.method, Some("POST"));
            assert_eq!(request.path, Some(format!("/{}", op.name()).as_str()));
            assert!(
                request
                    .headers
                    .iter()
                    .any(|h| h.name.eq_ignore_ascii_case("authorization")
                        && h.value.starts_with(b"AWS4-HMAC-SHA256 ")),
                "unsigned request"
            );
            let mut lengths = request
                .headers
                .iter()
                .filter(|h| h.name.eq_ignore_ascii_case("content-length"));
            let length = std::str::from_utf8(lengths.next().expect("Content-Length").value)
                .unwrap()
                .parse::<usize>()
                .expect("length");
            assert!(lengths.next().is_none() && length <= MAX_REQUEST - head);
            break (head, head + length);
        }
    };
    assert!(used <= end, "unexpected pipelining");
    socket
        .read_exact(&mut buffer[used..end])
        .await
        .expect("request body");
    let actual: serde_json::Value =
        serde_json::from_slice(&buffer[head..end]).expect("request JSON");
    let mut expected = serde_json::json!({"MaxResults": ITEMS});
    if page > 0 {
        expected["NextToken"] = fixtures::token(op.name(), ITEMS, page).into();
    }
    assert_eq!(actual, expected, "wrong dependent page, token or page size");
}
