use super::trim;
use http::header::{AUTHORIZATION, HOST, USER_AGENT};
use http::{HeaderMap, HeaderValue};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn ensure(condition: bool, message: &str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

#[test]
fn trimming_leaves_every_signed_header_as_it_was_signed() -> TestResult {
    let token = HeaderValue::from_static("session-token");
    let signed = [
        (
            HOST.as_str(),
            HeaderValue::from_static("ec2.us-east-1.amazonaws.com"),
        ),
        ("x-amz-date", HeaderValue::from_static("20261214T000000Z")),
        (
            "x-amz-user-agent",
            HeaderValue::from_static("aws-sdk-rust/1"),
        ),
        ("x-amz-security-token", token),
        (
            AUTHORIZATION.as_str(),
            HeaderValue::from_static("AWS4-HMAC-SHA256 x"),
        ),
    ];
    let mut headers = HeaderMap::new();
    for (name, value) in &signed {
        headers.insert(*name, value.clone());
    }
    headers.insert(
        USER_AGENT,
        HeaderValue::from_static("aws-sdk-rust/1 os/linux"),
    );
    headers.append("amz-sdk-invocation-id", HeaderValue::from_static("a"));
    headers.append("amz-sdk-invocation-id", HeaderValue::from_static("b"));
    headers.insert("amz-sdk-request", HeaderValue::from_static("attempt=1"));

    trim(&mut headers);

    for (name, value) in &signed {
        ensure(headers.get(*name) == Some(value), "a signed header changed")?;
    }
    ensure(
        headers.len() == signed.len().saturating_add(1),
        "an unsigned SDK header was still sent",
    )?;
    ensure(
        headers
            .get("x-amz-security-token")
            .is_some_and(HeaderValue::is_sensitive),
        "the session token may be indexed by HTTP/2",
    )?;
    ensure(
        headers
            .get(AUTHORIZATION)
            .is_some_and(|value| value.is_sensitive() && format!("{value:?}") == "Sensitive"),
        "the signature may be logged or indexed by HTTP/2",
    )?;
    ensure(
        headers
            .get(USER_AGENT)
            .is_some_and(|agent| agent.len() < 16),
        "the user agent kept its long value",
    )
}
