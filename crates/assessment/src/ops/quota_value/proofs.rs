use super::{QuotaInputError, QuotaQuantity, QuotaSnapshotRecord, QuotaUsage, parse_quota_value};

fn snapshot<'a>(limit: &'a str, usage: Option<&'a str>) -> QuotaSnapshotRecord<'a> {
    QuotaSnapshotRecord {
        code: "L-1",
        account: "123456789012",
        region: "us-west-2",
        limit,
        usage,
        unit: "requests/second",
    }
}

#[kani::proof]
#[kani::unwind(64)]
fn valid_quota_preserves_limit_and_usage() {
    let result = parse_quota_value(&snapshot("100.25", Some("60.125")));
    kani::cover!(result.is_ok(), "valid quota snapshot reachable");
    match result {
        Ok(value) => {
            assert_eq!(value.limit.coefficient(), 10_025);
            assert_eq!(value.limit.scale(), 2);
            assert_eq!(
                value.usage,
                QuotaUsage::Known(QuotaQuantity::parse("60.125").unwrap_or(QuotaQuantity {
                    coefficient: 0,
                    scale: 0,
                }))
            );
            assert_eq!(value.code.as_str(), "L-1");
            assert_eq!(value.account.as_str(), "123456789012");
            assert_eq!(value.unit.as_str(), "requests/second");
        }
        Err(_) => assert!(false),
    }
}

#[kani::proof]
#[kani::unwind(64)]
fn missing_usage_keeps_known_limit() {
    let result = parse_quota_value(&snapshot("100.25", None));
    kani::cover!(result.is_ok(), "usage-absent snapshot reachable");
    match result {
        Ok(value) => {
            assert_eq!(value.limit.coefficient(), 10_025);
            assert_eq!(value.limit.scale(), 2);
            assert_eq!(value.usage, QuotaUsage::Unknown);
        }
        Err(_) => assert!(false),
    }
}

#[kani::proof]
#[kani::unwind(96)]
fn negative_nonnumeric_and_overflow_are_rejected() {
    let selector = match kani::any::<u8>() {
        0 => ("-1", "-1"),
        1 => ("abc", "1"),
        2 => ("100.25", "1.1234567"),
        3 => ("1000000000000000000000000000000000000000", "1"),
        _ => ("100.25", ""),
    };
    let result = parse_quota_value(&snapshot(selector.0, Some(selector.1)));
    kani::cover!(result.is_err(), "invalid quantity rejected");
    kani::cover!(selector.0 == "-1", "negative limit reachable");
    kani::cover!(selector.1 == "-1", "negative usage reachable");
    kani::cover!(selector.1 == "abc", "nonnumeric usage reachable");
    kani::cover!(selector.1 == "1.1234567", "excess scale reachable");
    kani::cover!(
        selector.0 == "1000000000000000000000000000000000000000",
        "excess digits reachable"
    );
    assert_eq!(result.err(), Some(QuotaInputError::InvalidQuantity));
}
