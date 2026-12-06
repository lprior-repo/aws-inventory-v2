//! Retry policy: which failures are retried, how long to wait, and how an
//! AWS error response becomes a short, safe error code.

use std::time::Duration;

/// Attempts per page, including the first: throttling, 5xx and other connection errors.
pub const MAX_ATTEMPTS: u32 = 8;
/// Connect and read timeouts retried at most this many times per page.
pub const TIMEOUT_RETRIES: u32 = 2;
/// Attempts for a transient name-resolution failure, including the first. The final
/// result is cached for the sweep, so other chains of the same host do not repeat it.
pub const DNS_ATTEMPTS: u32 = 3;
pub const BACKOFF_BASE: Duration = Duration::from_millis(50);
pub const BACKOFF_CAP: Duration = Duration::from_secs(5);
/// Error bodies are only inspected up to this size.
const ERROR_BODY_CAP: usize = 64 << 10;
/// Longest error code kept, so a hostile body cannot fill the report.
const MAX_CODE: usize = 128;
/// Longest error message searched for clock-skew wording.
const MAX_MESSAGE: usize = 1024;

/// Error codes that mean "try again" whatever the HTTP status.
const RETRY_CODES: &[&str] = &[
    "Throttling",
    "ThrottlingException",
    "ThrottledException",
    "RequestThrottled",
    "RequestThrottledException",
    "RequestLimitExceeded",
    "TooManyRequestsException",
    "EC2ThrottledException",
    "SlowDown",
    "ProvisionedThroughputExceededException",
    "BandwidthLimitExceeded",
    "RequestTimeout",
    "RequestTimeoutException",
    "InternalFailure",
    "InternalError",
    "ServiceUnavailable",
    "ServiceUnavailableException",
];
const RETRY_STATUS: &[u16] = &[429, 500, 502, 503, 504];

/// Code recorded for a request that the clock or signature check rejected.
/// Retrying with the same clock never helps, so it is never retried.
pub const CLOCK_SKEW: &str = "ClockSkew";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Retry,
    Stop,
}

/// Codes of AWS's rate limits. They are paced by the lane of the request (see [`crate::lane`]),
/// not by the page's backoff.
const THROTTLE_CODES: &[&str] = &[
    "Throttling",
    "ThrottlingException",
    "ThrottledException",
    "RequestThrottled",
    "RequestThrottledException",
    "RequestLimitExceeded",
    "TooManyRequestsException",
    "EC2ThrottledException",
    "SlowDown",
    "PriorRequestNotComplete",
    "ProvisionedThroughputExceededException",
    "BandwidthLimitExceeded",
    "TransactionInProgressException",
];

/// Whether a failure is a rate limit: HTTP 429, or one of [`THROTTLE_CODES`] whatever the status.
pub fn is_throttle(status: u16, code: &str) -> bool {
    status == 429 || THROTTLE_CODES.contains(&code)
}

/// Retry decision for an HTTP status and an error code.
pub fn classify(status: u16, code: &str) -> Verdict {
    if RETRY_STATUS.contains(&status) || RETRY_CODES.contains(&code) {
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

/// Waits before a retry. A `Retry-After` value from the server is honored but
/// never longer than the backoff cap; without one, full jitter is used.
pub fn wait_for(retry: u32, retry_after: Option<Duration>, roll: u64) -> Duration {
    let ceiling = backoff_ceiling(retry);
    match retry_after {
        Some(hint) => hint.min(BACKOFF_CAP),
        None => jittered(ceiling, roll),
    }
}

/// Uses the `x-amzn-errortype` header when the body named no error code. JSON
/// protocols send the code only there; `sanitize` drops the `:<uri>` suffix.
/// `code` is the body's answer, or `HTTP<status>` when it had none.
pub fn code_with_header(status: u16, code: String, header: Option<&str>) -> String {
    if code != format!("HTTP{status}") {
        return code;
    }
    let Some(header) = header.filter(|h| !h.trim().is_empty()) else {
        return code;
    };
    let raw = sanitize(header);
    if clock_skew(&raw, None) {
        CLOCK_SKEW.to_owned()
    } else {
        canonical(raw)
    }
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
/// Clock and signature-time failures become [`CLOCK_SKEW`].
pub fn error_code(status: u16, body: &[u8]) -> String {
    let body = &body[..body.len().min(ERROR_BODY_CAP)];
    let raw = json_field(body, &["__type", "code", "Code"]).or_else(|| xml_text(body, b"Code"));
    let Some(raw) = raw else {
        return format!("HTTP{status}");
    };
    let code = sanitize(&raw);
    if clock_skew(&code, error_message(body).as_deref()) {
        return CLOCK_SKEW.to_owned();
    }
    canonical(code)
}

/// Request-time failures: the signature date is outside the server's window, or
/// the signature failed and the message blames the time.
pub fn clock_skew(code: &str, message: Option<&str>) -> bool {
    match code {
        "RequestExpired" | "RequestTimeTooSkewed" => true,
        "InvalidSignatureException" => message.is_some_and(|m| {
            let m = m.to_ascii_lowercase();
            m.contains("time") || m.contains("expired") || m.contains("skew")
        }),
        _ => false,
    }
}

/// Whether a failure means the credentials in use have expired, so a refresh and one more
/// try of the page can help. `ExpiredCredentials` always does. `ClockSkew` covers
/// `RequestExpired` too, which counts only when the credentials in use have also run out.
/// A request that is expired while its credentials are still valid is a clock problem.
pub fn credentials_expired(code: &str, expires_at: Option<i64>, now: i64) -> bool {
    match code {
        "ExpiredCredentials" => true,
        CLOCK_SKEW => expires_at.is_some_and(|expires| expires <= now),
        _ => false,
    }
}

/// Expired session credentials get one code, which the sweep reports as such.
/// That code is never retried.
fn canonical(code: String) -> String {
    match code.as_str() {
        "ExpiredToken" | "ExpiredTokenException" => "ExpiredCredentials".to_owned(),
        _ => code,
    }
}

/// The error message of a JSON or XML error body, capped in length.
fn error_message(body: &[u8]) -> Option<String> {
    let text = json_field(body, &["message", "Message"]).or_else(|| xml_text(body, b"Message"))?;
    Some(text.chars().take(MAX_MESSAGE).collect())
}

fn json_field(body: &[u8], keys: &[&str]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    keys.iter()
        .find_map(|k| value.get(*k).and_then(serde_json::Value::as_str))
        .map(str::to_owned)
}

/// Text of the first `<name>...</name>` element.
fn xml_text(body: &[u8], name: &[u8]) -> Option<String> {
    let mut open = b"<".to_vec();
    open.extend_from_slice(name);
    open.push(b'>');
    let mut close = b"</".to_vec();
    close.extend_from_slice(name);
    close.push(b'>');
    let start = find(body, &open)? + open.len();
    let len = find(&body[start..], &close)?;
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
    fn every_listed_throttle_and_server_code_is_retryable() {
        for code in [
            "ThrottledException",
            "RequestThrottledException",
            "EC2ThrottledException",
            "PriorRequestNotComplete",
            "ProvisionedThroughputExceededException",
            "BandwidthLimitExceeded",
            "TransactionInProgressException",
            "RequestTimeout",
            "RequestTimeoutException",
            "InternalFailure",
            "ServiceUnavailable",
            "ServiceUnavailableException",
            "InternalError",
        ] {
            assert_eq!(classify(400, code), Verdict::Retry, "{code}");
        }
    }

    #[test]
    fn every_documented_throttle_code_enters_the_rate_limit_lane() {
        for code in THROTTLE_CODES {
            assert!(is_throttle(400, code), "{code}");
        }
        assert!(is_throttle(429, "UnknownServiceCode"));
        assert!(!is_throttle(400, "PriorRequestNotComplete"));
        assert!(!is_throttle(400, "TransactionInProgressException"));
        assert!(!is_throttle(400, "InternalError"));
        assert!(!is_throttle(400, "RequestTimeout"));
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
    fn header_code_is_used_only_when_the_body_named_none() {
        assert_eq!(
            code_with_header(
                400,
                "HTTP400".to_owned(),
                Some("ThrottlingException:http://x")
            ),
            "ThrottlingException"
        );
        assert_eq!(
            code_with_header(400, "ValidationError".to_owned(), Some("Other")),
            "ValidationError"
        );
        assert_eq!(
            code_with_header(403, "HTTP403".to_owned(), Some("RequestExpired:uri")),
            CLOCK_SKEW
        );
        assert_eq!(code_with_header(500, "HTTP500".to_owned(), None), "HTTP500");
    }

    #[test]
    fn retry_after_is_honored_up_to_the_backoff_cap() {
        assert_eq!(
            wait_for(1, Some(Duration::from_secs(2)), 0),
            Duration::from_secs(2)
        );
        assert_eq!(wait_for(1, Some(Duration::from_secs(600)), 0), BACKOFF_CAP);
        assert!(wait_for(3, None, u64::MAX) <= backoff_ceiling(3));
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

    #[test]
    fn only_expired_credentials_trigger_a_refresh() {
        assert!(credentials_expired("ExpiredCredentials", None, 0));
        assert!(credentials_expired(CLOCK_SKEW, Some(100), 100));
        assert!(!credentials_expired(CLOCK_SKEW, Some(200), 100));
        assert!(!credentials_expired(CLOCK_SKEW, None, 100));
        assert!(!credentials_expired("AccessDenied", Some(0), 100));
    }

    #[test]
    fn clock_skew_codes_are_their_own_error_and_are_not_retried() {
        let expired = br#"{"__type":"RequestExpired","message":"Request has expired"}"#;
        assert_eq!(error_code(403, expired), CLOCK_SKEW);
        let xml = b"<ErrorResponse><Error><Code>RequestTimeTooSkewed</Code><Message>skew</Message></Error></ErrorResponse>";
        assert_eq!(error_code(403, xml), CLOCK_SKEW);
        let sig_time = br#"{"__type":"InvalidSignatureException","message":"Signature expired: 20260101 is now earlier"}"#;
        assert_eq!(error_code(403, sig_time), CLOCK_SKEW);
        let sig_key = br#"{"__type":"InvalidSignatureException","message":"bad key"}"#;
        assert_eq!(error_code(403, sig_key), "InvalidSignatureException");
        assert_eq!(classify(403, CLOCK_SKEW), Verdict::Stop);
    }
}
