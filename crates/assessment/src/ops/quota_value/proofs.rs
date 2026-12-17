use super::{QuotaInputError, QuotaQuantity, QuotaSnapshotRecord, QuotaUsage, parse_quota_value};

fn snapshot<'a>(limit: &'a str, usage: Option<&'a str>) -> QuotaSnapshotRecord<'a> {
    QuotaSnapshotRecord {
        code: "L-1",
        account: "123456789012",
        region: "global",
        limit,
        usage,
        unit: "requests/second",
    }
}

#[kani::proof]
#[kani::unwind(18)]
fn valid_quota_preserves_limit_and_usage() {
    let result = parse_quota_value(&snapshot("100.25", Some("60.125")));
    kani::cover!(result.is_ok(), "valid quota snapshot reachable");
    match result {
        Ok(value) => {
            assert_eq!(value.limit.coefficient(), 10_025);
            assert_eq!(value.limit.scale(), 2);
            let QuotaUsage::Known(usage) = value.usage else {
                assert!(false);
                return;
            };
            assert_eq!(usage.coefficient(), 60_125);
            assert_eq!(usage.scale(), 3);
            assert_eq!(value.code.as_str(), "L-1");
            assert_eq!(value.account.as_str(), "123456789012");
            assert_eq!(value.unit.as_str(), "requests/second");
        }
        Err(_) => assert!(false),
    }
}

#[kani::proof]
#[kani::unwind(18)]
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
#[kani::unwind(18)]
fn invalid_limit_or_usage_rejects_the_snapshot() {
    match kani::any::<u8>() {
        0 => reject_limit_and_usage("-1"),
        1 => reject_limit_and_usage("abc"),
        2 => reject_limit_and_usage("1.1234567"),
        _ => reject_limit_and_usage(""),
    }
}

fn reject_limit_and_usage(bad: &str) {
    let limit = parse_quota_value(&snapshot(bad, Some("1"))).err();
    let usage = parse_quota_value(&snapshot("100.25", Some(bad))).err();
    assert_eq!(limit, Some(QuotaInputError::InvalidQuantity));
    assert_eq!(usage, Some(QuotaInputError::InvalidQuantity));
    kani::cover!(bad == "-1", "negative limit and usage rejected");
    kani::cover!(bad == "abc", "nonnumeric limit and usage rejected");
    kani::cover!(bad == "1.1234567", "excess scale rejected");
    kani::cover!(bad.is_empty(), "empty quantity rejected");
}

#[kani::proof]
#[kani::unwind(42)]
fn digit_limit_rejects_excess_precision() {
    let max = QuotaQuantity::parse("99999999999999999999999999999999999999");
    let extra = QuotaQuantity::parse("100000000000000000000000000000000000000");
    let oversized = QuotaQuantity::parse("1000000000000000000000000000000000000000");
    assert_eq!(
        max.as_ref().map(QuotaQuantity::coefficient),
        Ok(10_u128.pow(38) - 1)
    );
    assert_eq!(extra, Err(QuotaInputError::InvalidQuantity));
    assert_eq!(oversized, Err(QuotaInputError::InvalidQuantity));
    kani::cover!(max.is_ok(), "38 digits accepted");
    kani::cover!(
        extra.is_err(),
        "39 digits rejected without integer overflow"
    );
    kani::cover!(oversized.is_err(), "oversized input rejected");
}
