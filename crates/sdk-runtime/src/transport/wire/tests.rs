use http::header::{AUTHORIZATION, HOST, USER_AGENT};
use http::{HeaderMap, HeaderValue};
use rustls::{NamedGroup, RootCertStore};

use super::{tls_builder, trim};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn ensure(condition: bool, message: &str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn groups(choice: Option<&str>) -> TestResult<Vec<NamedGroup>> {
    let config = tls_builder(choice)?
        .with_root_certificates(RootCertStore::empty())
        .with_no_client_auth();
    Ok(config
        .crypto_provider()
        .kx_groups
        .iter()
        .map(|group| group.name())
        .collect())
}

#[test]
fn trimming_leaves_every_signed_header_as_it_was_signed() -> TestResult {
    let mut token = HeaderValue::from_static("session-token");
    token.set_sensitive(true);
    let signed = [
        (HOST.as_str(), HeaderValue::from_static("ec2.us-east-1.amazonaws.com")),
        ("x-amz-date", HeaderValue::from_static("20261214T000000Z")),
        ("x-amz-user-agent", HeaderValue::from_static("aws-sdk-rust/1")),
        ("x-amz-security-token", token),
        (AUTHORIZATION.as_str(), HeaderValue::from_static("AWS4-HMAC-SHA256 x")),
    ];
    let mut headers = HeaderMap::new();
    for (name, value) in &signed {
        headers.insert(*name, value.clone());
    }
    headers.insert(USER_AGENT, HeaderValue::from_static("aws-sdk-rust/1 os/linux"));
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
            .is_some_and(|token| !token.is_sensitive()),
        "the session token cannot enter the HTTP/2 header table",
    )?;
    ensure(
        headers
            .get(USER_AGENT)
            .is_some_and(|agent| agent.len() < 16),
        "the user agent kept its long value",
    )
}

#[test]
fn classical_key_exchange_drops_only_the_hybrid_groups() -> TestResult {
    let default = groups(None)?;
    let classical = groups(Some(" classical "))?;
    ensure(groups(Some("default"))? == default, "default changed the groups")?;
    ensure(
        classical.contains(&NamedGroup::X25519),
        "classical key exchange lost X25519",
    )?;
    ensure(
        !classical.contains(&NamedGroup::X25519MLKEM768),
        "classical key exchange still offers a hybrid group",
    )?;
    ensure(
        classical.iter().all(|group| default.contains(group)),
        "classical key exchange added a group",
    )
}

#[test]
fn unknown_key_exchange_choice_is_rejected() -> TestResult {
    ensure(
        tls_builder(Some("fast")).is_err(),
        "an unknown key exchange choice was accepted",
    )
}
