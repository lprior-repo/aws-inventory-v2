//! Retry policy: which failures are retried, how long to wait, and how an
//! AWS error response becomes a short, safe error code.

use std::time::Duration;

/// Attempts per page, including the first.
pub const MAX_ATTEMPTS: u32 = 8;
pub const BACKOFF_BASE: Duration = Duration::from_millis(50);
pub const BACKOFF_CAP: Duration = Duration::from_secs(5);
/// Error bodies are only inspected up to this size.
const ERROR_BODY_CAP: usize = 64 << 10;
/// Longest error code kept, so a hostile body cannot fill the report.
const MAX_CODE: usize = 128;

const THROTTLE_CODES: &[&str] = &[
    "Throttling",
    "ThrottlingException",
    "RequestLimitExceeded",
    "TooManyRequestsException",
    "SlowDown",
    "RequestThrottled",
];
const RETRY_STATUS: &[u16] = &[429, 500, 502, 503, 504];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Retry,
    Stop,
}

/// Retry decision for an HTTP status and an error code.
pub fn classify(status: u16, code: &str) -> Verdict {
    if RETRY_STATUS.contains(&status) || THROTTLE_CODES.contains(&code) {
        Verdict::Retry
    } else {
        Verdict::Stop
    }
}

/// Upper bound of the wait before retry number `retry` (1 for the first retry):
/// `base * 2^(retry-1)`, capped.
pub fn backoff_ceiling(retry: u32) -> Duration {
    let shift = retry.saturating_sub(1).min(20);
    BACKOFF_BASE.saturating_mul(1 << shift).min(BACKOFF_CAP)
}

/// Full jitter: a wait uniformly chosen in `0..=ceiling` from `roll`.
pub fn jittered(ceiling: Duration, roll: u64) -> Duration {
    let ceiling_us = u64::try_from(ceiling.as_micros()).unwrap_or(u64::MAX);
    Duration::from_micros(roll % (ceiling_us + 1))
}

/// SplitMix64: a small generator for retry jitter. Not for anything secret.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Error code for a non-2xx response: JSON `__type` or `code`, else XML `<Code>`, else `HTTP<status>`.
pub fn error_code(status: u16, body: &[u8]) -> String {
    let body = &body[..body.len().min(ERROR_BODY_CAP)];
    json_code(body)
        .or_else(|| xml_code(body))
        .map(|raw| canonical(sanitize(&raw)))
        .unwrap_or_else(|| format!("HTTP{status}"))
}

/// Expired session credentials get one code, which the sweep reports as such.
/// That code is never retried.
fn canonical(code: String) -> String {
    match code.as_str() {
        "ExpiredToken" | "ExpiredTokenException" => "ExpiredCredentials".to_owned(),
        _ => code,
    }
}

fn json_code(body: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    ["__type", "code", "Code"]
        .iter()
        .find_map(|k| value.get(*k).and_then(serde_json::Value::as_str))
        .map(str::to_owned)
}

fn xml_code(body: &[u8]) -> Option<String> {
    let start = find(body, b"<Code>")? + b"<Code>".len();
    let len = find(&body[start..], b"</Code>")?;
    std::str::from_utf8(&body[start..start + len])
        .ok()
        .map(str::to_owned)
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// `com.amazonaws.x#Name:detail` becomes `Name`. Anything that is not a plain
/// identifier becomes `Unknown`.
pub fn sanitize(raw: &str) -> String {
    let after_hash = raw.rsplit_once('#').map_or(raw, |(_, name)| name);
    let name = after_hash.split(':').next().unwrap_or("").trim();
    let plain = !name.is_empty()
        && name.len() <= MAX_CODE
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-');
    if plain {
        name.to_owned()
    } else {
        "Unknown".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_error_types_are_reduced_to_their_name() {
        let body = br#"{"__type":"com.amazonaws.dynamodb.v20120810#ProvisionedThroughputExceededException","message":"x"}"#;
        assert_eq!(
            error_code(400, body),
            "ProvisionedThroughputExceededException"
        );
        let colon = br#"{"__type":"ThrottlingException:http://internal.amazon.com/coral/"}"#;
        assert_eq!(error_code(400, colon), "ThrottlingException");
        let code = br#"{"code":"AccessDeniedException","message":"no"}"#;
        assert_eq!(error_code(403, code), "AccessDeniedException");
    }

    #[test]
    fn xml_error_codes_are_read_from_code_elements() {
        let query = b"<ErrorResponse><Error><Type>Sender</Type><Code>AccessDenied</Code><Message>m</Message></Error></ErrorResponse>";
        assert_eq!(error_code(403, query), "AccessDenied");
        let ec2 = b"<?xml version=\"1.0\"?><Response><Errors><Error><Code>UnauthorizedOperation</Code><Message>x</Message></Error></Errors><RequestID>r</RequestID></Response>";
        assert_eq!(error_code(403, ec2), "UnauthorizedOperation");
    }

    #[test]
    fn missing_or_hostile_codes_fall_back_safely() {
        assert_eq!(error_code(503, b""), "HTTP503");
        assert_eq!(error_code(500, b"<html>oops</html>"), "HTTP500");
        assert_eq!(error_code(400, br#"{"__type":"a b\n<script>"}"#), "Unknown");
        let huge = format!(r#"{{"__type":"{}"}}"#, "A".repeat(500));
        assert_eq!(error_code(400, huge.as_bytes()), "Unknown");
    }

    #[test]
    fn throttling_and_5xx_are_retried_and_everything_else_is_not() {
        assert_eq!(classify(503, "ServiceUnavailable"), Verdict::Retry);
        assert_eq!(classify(429, "TooManyRequests"), Verdict::Retry);
        assert_eq!(classify(500, "InternalError"), Verdict::Retry);
        assert_eq!(classify(502, "HTTP502"), Verdict::Retry);
        assert_eq!(classify(504, "HTTP504"), Verdict::Retry);
        assert_eq!(classify(400, "Throttling"), Verdict::Retry);
        assert_eq!(classify(400, "RequestLimitExceeded"), Verdict::Retry);
        assert_eq!(classify(400, "SlowDown"), Verdict::Retry);
        for code in [
            "AccessDenied",
            "UnauthorizedOperation",
            "AuthFailure",
            "OptInRequired",
            "InvalidClientTokenId",
            "UnrecognizedClientException",
            "SubscriptionRequiredException",
        ] {
            assert_eq!(classify(403, code), Verdict::Stop, "{code}");
        }
        assert_eq!(classify(400, "ValidationError"), Verdict::Stop);
    }

    #[test]
    fn backoff_doubles_and_never_exceeds_the_cap() {
        assert_eq!(backoff_ceiling(1), Duration::from_millis(50));
        assert_eq!(backoff_ceiling(2), Duration::from_millis(100));
        assert_eq!(backoff_ceiling(7), Duration::from_millis(3200));
        assert_eq!(backoff_ceiling(8), BACKOFF_CAP);
        for retry in 0..200 {
            assert!(backoff_ceiling(retry) <= BACKOFF_CAP);
        }
    }

    #[test]
    fn full_jitter_stays_within_the_ceiling() {
        let mut rng = Rng::new(7);
        for retry in 1..=MAX_ATTEMPTS {
            let ceiling = backoff_ceiling(retry);
            for _ in 0..1000 {
                assert!(jittered(ceiling, rng.next_u64()) <= ceiling);
            }
        }
        assert_eq!(jittered(Duration::ZERO, u64::MAX), Duration::ZERO);
        assert!(jittered(BACKOFF_CAP, u64::MAX) <= BACKOFF_CAP);
    }

    #[test]
    fn expired_credentials_have_their_own_code_and_are_not_retried() {
        let body = br#"{"__type":"com.amazonaws.sts#ExpiredTokenException","message":"expired"}"#;
        let code = error_code(400, body);
        assert_eq!(code, "ExpiredCredentials");
        assert_eq!(classify(400, &code), Verdict::Stop);
        let short = br#"{"__type":"ExpiredToken"}"#;
        assert_eq!(error_code(403, short), "ExpiredCredentials");
    }
}
