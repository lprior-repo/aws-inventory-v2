use super::connect;
use super::identity;
use super::loopback;
use crate::GraphError;

fn assert_identity(input: &str, expected: &str) -> Result<(), Box<dyn std::error::Error>> {
    let (_, actual) = connect(input)?;
    assert_eq!(actual, expected);
    Ok(())
}

fn assert_invalid(input: &str) -> Result<(), Box<dyn std::error::Error>> {
    match connect(input) {
        Ok((_, _)) => Err("expected invalid endpoint".into()),
        Err(GraphError::Command(message)) => {
            assert_eq!(message, "invalid graph endpoint");
            Ok(())
        }
        Err(other) => Err(format!("unexpected error: {other:?}").into()),
    }
}

fn assert_remote_unverified(input: &str) -> Result<(), Box<dyn std::error::Error>> {
    match connect(input) {
        Ok((_, _)) => Err("expected unverified remote endpoint".into()),
        Err(GraphError::Command(message)) => {
            assert_eq!(
                message,
                "remote graph endpoints require verified TLS (rediss://)"
            );
            Ok(())
        }
        Err(other) => Err(format!("unexpected error: {other:?}").into()),
    }
}

#[test]
fn loopback_table_matches_ip_oracle() {
    for (host, expected) in [
        ("localhost", true),
        ("LOCALHOST", true),
        ("LocalHost", true),
        ("localhost.", false),
        ("localhost.evil", false),
        ("127.0.0.1", true),
        ("127.0.0.0", true),
        ("127.255.255.255", true),
        ("127.1", false),
        ("::ffff:127.0.0.1", false),
        ("[::1]", false),
        ("::1", true),
        ("0:0:0:0:0:0:0:1", true),
        ("::2", false),
        ("10.0.0.1", false),
        ("192.168.0.1", false),
        ("128.0.0.1", false),
        ("126.0.0.1", false),
        ("255.255.255.255", false),
        ("1.2.3.4", false),
        ("", false),
        (" ", false),
    ] {
        assert_eq!(loopback(host), expected, "host {host:?}");
    }
}

#[test]
fn identity_normalizes_hosts_and_omits_only_zero_databases() {
    for (scheme, host, port, db, expected) in [
        ("redis", "127.0.0.1", 6379, 0, "redis://127.0.0.1:6379"),
        ("redis", "127.0.0.1", 6379, 1, "redis://127.0.0.1:6379/1"),
        ("redis", "LOCALHOST", 6379, 0, "redis://localhost:6379"),
        ("redis", "LocalHost", 6379, 2, "redis://localhost:6379/2"),
        ("redis", "::1", 9998, 0, "redis://[::1]:9998"),
        ("redis", "::1", 9998, 2, "redis://[::1]:9998/2"),
        ("redis", "FE80::1", 6379, 0, "redis://[fe80::1]:6379"),
        ("redis", "[::1]", 6379, 0, "redis://[::1]:6379"),
        (
            "rediss",
            "Graph.Example.Test",
            9999,
            4,
            "rediss://graph.example.test:9999/4",
        ),
        ("redis", "10.0.0.1", 0, 0, "redis://10.0.0.1:0"),
        ("redis", "127.0.0.1", 6379, -1, "redis://127.0.0.1:6379/-1"),
        (
            "redis",
            "127.0.0.1",
            6379,
            i64::MAX,
            "redis://127.0.0.1:6379/9223372036854775807",
        ),
    ] {
        assert_eq!(identity(scheme, host, port, db), expected);
    }
}

#[test]
fn connect_loopback_and_rediss_identity_redacts_credentials_and_explicit_zero()
-> Result<(), Box<dyn std::error::Error>> {
    assert_identity(
        "redis://user:secret@127.0.0.1:6379/0",
        "redis://127.0.0.1:6379/0",
    )?;
    assert_identity("redis://localhost/0?protocol=3", "redis://localhost:6379/0")?;
    assert_identity(
        "rediss://Graph.Example.Test/0",
        "rediss://graph.example.test:6379/0",
    )?;
    assert_identity("redis://localhost/1", "redis://localhost:6379/1")?;
    assert_identity("redis://[::1]:9998/", "redis://[::1]:9998")?;
    assert_identity(
        "rediss://user:secret@graph.example.test:9999/4",
        "rediss://graph.example.test:9999/4",
    )?;
    assert_identity("redis://127.0.0.1:6379", "redis://127.0.0.1:6379")?;
    Ok(())
}

#[test]
fn connect_remote_plain_and_insecure_rediss_require_verified_tls()
-> Result<(), Box<dyn std::error::Error>> {
    assert_remote_unverified("redis://user:secret@localhost.example.test/0")?;
    assert_remote_unverified("redis://[::2]/0")?;
    assert_remote_unverified("redis://10.0.0.1:6379/0")?;
    assert_remote_unverified("redis://192.168.0.1:6379")?;
    assert_remote_unverified("rediss://graph.example.test:6380/#insecure")?;
    assert_remote_unverified("redis://localhost.evil:6379")?;
    Ok(())
}

#[cfg(unix)]
#[test]
fn connect_unix_identity_uses_db_query_and_accepts_path() -> Result<(), Box<dyn std::error::Error>>
{
    assert_identity(
        "unix:///tmp/graph.sock?db=7",
        "redis+unix:///tmp/graph.sock?db=7",
    )?;
    assert_invalid("unix:///tmp/graph%0A.sock")?;
    assert_identity(
        "unix:///tmp/graph.sock",
        "redis+unix:///tmp/graph.sock?db=0",
    )?;
    Ok(())
}

#[test]
fn connect_length_and_control_boundaries_are_exact() -> Result<(), Box<dyn std::error::Error>> {
    let prefix = "redis://user:";
    let suffix = "@127.0.0.1:6379";
    let password_4096 = "a".repeat(4096 - prefix.len() - suffix.len());
    let endpoint_4096 = format!("{prefix}{password_4096}{suffix}");
    assert_eq!(endpoint_4096.len(), 4096);
    assert_identity(&endpoint_4096, "redis://127.0.0.1:6379")?;
    let password_4097 = "a".repeat(4097 - prefix.len() - suffix.len());
    let endpoint_4097 = format!("{prefix}{password_4097}{suffix}");
    assert_eq!(endpoint_4097.len(), 4097);
    assert_invalid(&endpoint_4097)?;
    assert_invalid("redis://127.0.0.1:6379/\x01")?;
    assert_invalid("redis://127.0.0.1:6379/\t")?;
    assert_invalid("redis://user:se\u{85}cret@localhost/")?;
    assert_invalid("redis://localhost/not-a-db")?;
    assert_invalid("")?;
    assert_invalid("bad://user:pass@host")?;
    Ok(())
}
