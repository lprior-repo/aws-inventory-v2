use super::*;

const TYPICAL: &str = "\
Limit                     Soft Limit           Hard Limit           Units
Max cpu time              unlimited            unlimited            seconds
Max open files            1024                 524288               files";

#[test]
fn given_typical_limits_when_parsing_then_files_value() {
    assert_eq!(parse_soft_open_files(TYPICAL), Some(SoftLimit::Files(1024)));
}

#[test]
fn given_unlimited_line_when_parsing_then_unlimited() {
    let text = "Max open files            unlimited            unlimited            files";
    assert_eq!(parse_soft_open_files(text), Some(SoftLimit::Unlimited));
}

#[test]
fn given_no_max_open_files_line_when_parsing_then_none() {
    let text = "Max cpu time              unlimited            unlimited            seconds";
    assert_eq!(parse_soft_open_files(text), None);
}

#[test]
fn given_non_numeric_soft_value_when_parsing_then_none() {
    let text = "Max open files            many                 524288               files";
    assert_eq!(parse_soft_open_files(text), None);
}

#[test]
fn given_empty_soft_value_when_parsing_then_none() {
    let text = "Max open files";
    assert_eq!(parse_soft_open_files(text), None);
}

#[test]
fn given_hard_limit_unlimited_when_parsing_then_soft_value() {
    let text = "Max open files            1024                 unlimited            files";
    assert_eq!(parse_soft_open_files(text), Some(SoftLimit::Files(1024)));
}

#[test]
fn local_port_range_counts_inclusive_endpoints() {
    assert_eq!(parse_local_port_range("32768 60999"), Some(28_232));
}

#[test]
fn malformed_local_port_range_is_rejected() {
    assert_eq!(parse_local_port_range("60999 32768"), None);
    assert_eq!(parse_local_port_range("1 2 extra"), None);
    assert_eq!(parse_local_port_range("low high"), None);
    assert_eq!(parse_local_port_range("0 1"), None);
    assert_eq!(parse_local_port_range("1 65536"), None);
}

#[test]
fn machine_bound_uses_the_smaller_open_file_or_port_limit() {
    assert_eq!(
        machine_bound(Some(SoftLimit::Files(1_024)), Some(28_232)),
        768
    );
    assert_eq!(
        machine_bound(Some(SoftLimit::Unlimited), Some(28_232)),
        28_232
    );
    assert_eq!(machine_bound(Some(SoftLimit::Unlimited), Some(100)), 100);
}

#[test]
fn unreadable_limits_use_their_documented_fallbacks() {
    assert_eq!(machine_bound(None, Some(50_000)), 256);
    assert_eq!(machine_bound(Some(SoftLimit::Unlimited), None), 28_232);
}

#[test]
fn tight_descriptor_limits_keep_one_connection() {
    assert_eq!(machine_bound(Some(SoftLimit::Files(256)), Some(28_232)), 1);
    assert_eq!(machine_bound(Some(SoftLimit::Files(100)), Some(28_232)), 1);
}

#[test]
fn given_linux_environment_when_reading_then_some() {
    assert!(soft_open_files().is_some());
}
