use super::{columns, loopback, validate_credential_component};

#[test]
fn columns_accepts_exactly_four_non_empty_fields() {
    assert_eq!(
        columns("us-east-1\thttps://127.0.0.1:19001\tca.pem\tcredentials"),
        Ok([
            "us-east-1",
            "https://127.0.0.1:19001",
            "ca.pem",
            "credentials",
        ])
    );
    for malformed in [
        "\thost\tca\tkeys",
        "region\t\tca\tkeys",
        "region\thost\tca\t",
        "region\thost\tca\tkeys\t",
        "us-east-1\thttps://127.0.0.1:19001\tca.pem",
        "us-east-1\thttps://127.0.0.1:19001\tca.pem\tcredentials\textra",
        "us-east-1\thttps://127.0.0.1:19001\t\tcredentials",
    ] {
        assert_eq!(
            columns(malformed),
            Err("regional emulator row is malformed"),
        );
    }
}

#[test]
fn loopback_host_table_covers_names_ipv4_and_ipv6() {
    for loopback_host in [
        "localhost",
        "LOCALHOST",
        "127.0.0.1",
        "127.254.1.2",
        "[::1]",
        "::1",
        "127.255.255.255",
    ] {
        assert!(loopback(loopback_host), "{loopback_host}");
    }
    for routable_host in [
        "example.com",
        "8.8.8.8",
        "0.0.0.0",
        "[::2]",
        "[fe80::1]",
        "localhost.example",
        "128.0.0.0",
        "[::1",
        "::1]",
        "127.0.0.1:80",
    ] {
        assert!(!loopback(routable_host), "{routable_host}");
    }
}

#[test]
fn credential_components_reject_empty_oversize_and_control_bytes() {
    let invalid = Err("regional emulator credentials contain an invalid field");
    let boundary = "k".repeat(8192);
    let multibyte = "é".repeat(4096);
    assert_eq!(
        validate_credential_component(&multibyte),
        Ok(multibyte.as_str())
    );
    assert_eq!(
        validate_credential_component(&format!("{multibyte}x")),
        invalid
    );
    assert_eq!(
        validate_credential_component(&boundary),
        Ok(boundary.as_str())
    );
    assert_eq!(validate_credential_component(&"k".repeat(8193)), invalid);
    for field in ["", "key\nid", "key\tid", "\0key", "key\x7f"] {
        assert_eq!(validate_credential_component(field), invalid);
    }
}
