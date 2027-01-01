use super::{escape, guard, ordinal};

#[test]
fn escaping_appends_without_reencoding_prefix() {
    let mut out = b"x=%20&y=".to_vec();
    escape("+\0%2F🦀", &mut out);
    assert_eq!(out, b"x=%20&y=%2B%00%252F%F0%9F%A6%80");
}

fn percent_oracle(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[test]
fn escape_matches_unreserved_oracle() -> Result<(), Box<dyn std::error::Error>> {
    for text in [
        "",
        "abcXYZ018-_.~",
        "a b",
        "k/v?x=1&y=2",
        "héllo",
        "%",
        "\u{7F}\u{80}",
    ] {
        let mut actual = Vec::new();
        escape(text, &mut actual);
        assert_eq!(
            String::from_utf8(actual)?,
            percent_oracle(text),
            "escape diverged for {text:?}"
        );
    }
    Ok(())
}

#[test]
fn guard_depth_threshold_is_monotone_and_bounded() -> Result<(), Box<dyn std::error::Error>> {
    for depth in 0..=32 {
        guard(depth)?;
    }
    for depth in (33..=64).chain([usize::MAX]) {
        assert!(
            matches!(guard(depth), Err(super::EncodeError::Invalid(detail)) if detail == "input nesting exceeds record depth limit")
        );
    }
    Ok(())
}

#[test]
fn ordinal_is_one_based_and_saturates() -> Result<(), Box<dyn std::error::Error>> {
    for (index, expected) in [
        (0usize, "1"),
        (1, "2"),
        (9, "10"),
        (10, "11"),
        (999, "1000"),
    ] {
        assert_eq!(ordinal(index).encode(), expected, "ordinal({index})");
    }
    let mut ceiling = ordinal(usize::MAX);
    let expected = (usize::MAX as u128 + 1).min(u128::from(u64::MAX));
    assert_eq!(ceiling.encode(), expected.to_string());
    Ok(())
}
