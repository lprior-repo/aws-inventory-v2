use super::{NativeFilter, NativePageBudget, NativeReadError, NativeReadOptions, TagFilter};
use std::time::Duration;

#[test]
fn page_budget_boundaries_flip_exactly() -> Result<(), NativeReadError> {
    for (max_rows, max_bytes, accepted) in [
        (0, 1_024, false),
        (1, 1_024, true),
        (1_000, 1_024, true),
        (1_001, 1_024, false),
        (256, 1_023, false),
        (256, 16_777_216, true),
        (256, 16_777_217, false),
        (1_000, 16_777_216, true),
    ] {
        let budget = NativePageBudget {
            max_rows,
            max_bytes,
        };
        if accepted {
            assert_eq!(budget.validate()?, budget);
        } else {
            assert!(matches!(
                budget.validate(),
                Err(NativeReadError::PageBudget)
            ));
        }
    }
    Ok(())
}

fn check_filter(filter: &NativeFilter, accepted: bool) {
    let result = filter.validate();
    if accepted {
        assert!(matches!(result, Ok(())), "{filter:?}");
    } else {
        assert!(matches!(result, Err(NativeReadError::Filter)), "{filter:?}");
    }
}

#[test]
fn filter_text_is_bounded_in_bytes() {
    for (text, accepted) in [
        ("x".repeat(256), true),
        ("x".repeat(257), false),
        ("é".repeat(128), true),
        (format!("{}x", "é".repeat(128)), false),
        ("a\0b".into(), false),
        (String::new(), true),
    ] {
        check_filter(
            &NativeFilter {
                text: Some(text),
                ..Default::default()
            },
            accepted,
        );
    }
}

#[test]
fn window_bounds_are_nonnegative_and_strictly_ordered() {
    for (changed_since_ms, changed_before_ms, accepted) in [
        (Some(-1), None, false),
        (None, Some(-1), false),
        (None, Some(0), true),
        (Some(0), Some(1), true),
        (Some(10), Some(10), false),
        (Some(11), Some(10), false),
        (Some(10), Some(11), true),
        (Some(i64::MAX), None, true),
    ] {
        check_filter(
            &NativeFilter {
                changed_since_ms,
                changed_before_ms,
                ..Default::default()
            },
            accepted,
        );
    }
}

fn check_options(options: &NativeReadOptions, accepted: bool) -> Result<(), NativeReadError> {
    if !accepted {
        assert!(
            matches!(options.validate(), Err(NativeReadError::Options)),
            "{options:?}"
        );
        return Ok(());
    }
    let actual = options.validate()?;
    assert_eq!(actual.max_connections, options.max_connections);
    assert_eq!(actual.acquire_timeout, options.acquire_timeout);
    assert_eq!(actual.statement_timeout, options.statement_timeout);
    assert_eq!(actual.max_snapshot_age, options.max_snapshot_age);
    Ok(())
}

#[test]
fn option_duration_limits() -> Result<(), NativeReadError> {
    let defaults = NativeReadOptions::default();
    check_options(&defaults, true)?;
    for (value, statement, snapshot, acquire) in [
        (Duration::ZERO, false, false, false),
        (Duration::from_nanos(999_999), false, false, false),
        (Duration::from_millis(1), true, true, true),
        (Duration::from_secs(60), true, true, true),
        (Duration::new(60, 1), true, true, false),
        (Duration::from_secs(300), true, true, false),
        (Duration::new(300, 1), false, true, false),
        (Duration::from_secs(301), false, true, false),
        (Duration::from_secs(3600), false, true, false),
        (Duration::new(3600, 1), false, false, false),
        (Duration::from_secs(3601), false, false, false),
    ] {
        check_options(
            &NativeReadOptions {
                statement_timeout: value,
                ..defaults
            },
            statement,
        )?;
        check_options(
            &NativeReadOptions {
                max_snapshot_age: value,
                ..defaults
            },
            snapshot,
        )?;
        check_options(
            &NativeReadOptions {
                acquire_timeout: value,
                ..defaults
            },
            acquire,
        )?;
    }
    Ok(())
}

#[test]
fn tag_limits_apply_independently_to_key_and_value() {
    for (key, value, accepted) in [
        (String::new(), None, false),
        ("k".repeat(512), None, true),
        ("k".repeat(513), None, false),
        ("k\0".into(), None, false),
        ("k".into(), Some(String::new()), true),
        ("k".repeat(512), Some("é".repeat(512)), true),
        ("k".into(), Some("v".repeat(1025)), false),
        ("k".into(), Some("v\0".into()), false),
    ] {
        let filter = NativeFilter {
            tag: Some(TagFilter { key, value }),
            ..Default::default()
        };
        check_filter(&filter, accepted);
    }
}

#[test]
fn connection_count_limits() -> Result<(), NativeReadError> {
    for (max_connections, accepted) in [(0, false), (1, true), (32, true), (33, false)] {
        check_options(
            &NativeReadOptions {
                max_connections,
                ..Default::default()
            },
            accepted,
        )?;
    }
    Ok(())
}
