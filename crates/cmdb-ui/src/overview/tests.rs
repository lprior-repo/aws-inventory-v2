use super::{GROW_SECONDS, grown, history_coverage_label, scope_label};

#[test]
fn scope_caption_identifies_nondefault_record_classes() {
    use crate::data::{Filter, RecordClass};

    assert_eq!(
        scope_label(&Filter::default(), RecordClass::Deployed),
        "Select a kind, account, region or tag to open Inventory."
    );
    for class in [
        RecordClass::All,
        RecordClass::Excluded,
        RecordClass::Unknown,
    ] {
        let mut filter = Filter {
            class,
            ..Filter::default()
        };
        assert_eq!(
            scope_label(&filter, RecordClass::Deployed),
            format!("Filtered inventory  ·  {}", class.label())
        );
        filter.account = Some("example".to_owned());
        assert_eq!(
            scope_label(&filter, RecordClass::Deployed),
            format!("Filtered inventory  ·  {}  ·  example", class.label())
        );
    }
    assert_eq!(
        scope_label(
            &Filter {
                class: RecordClass::WithoutBenchmarks,
                ..Filter::default()
            },
            RecordClass::Deployed,
        ),
        "Filtered inventory  ·  awsi-bench- hidden"
    );
}

#[test]
fn all_records_workspace_only_shows_a_class_when_narrowed() {
    use crate::data::{Filter, RecordClass};

    let initial = Filter {
        class: RecordClass::All,
        ..Filter::default()
    };
    let unfiltered = "Select a kind, account, region or tag to open Inventory.";
    let mut filter = initial.clone();
    assert_eq!(scope_label(&filter, initial.class), unfiltered);
    filter.class = RecordClass::Deployed;
    assert_eq!(
        scope_label(&filter, initial.class),
        "Filtered inventory  ·  Resources"
    );
    filter = initial;
    assert_eq!(scope_label(&filter, RecordClass::All), unfiltered);
}

#[test]
fn history_coverage_distinguishes_missing_timestamps_from_known_buckets() {
    assert_eq!(
        history_coverage_label(&[0, 0, 0, 0, 0], 3),
        "0 of 3 timestamped · 3 unknown"
    );
    assert_eq!(
        history_coverage_label(&[0, 1, 0, 0], 3),
        "1 of 3 timestamped · 2 unknown"
    );
    assert_eq!(
        history_coverage_label(&[1, 1, 1, 0], 3),
        "3 of 3 timestamped · 0 unknown"
    );
}

#[test]
fn given_no_growth_running_then_a_bar_sits_at_its_target() {
    assert_eq!(grown(0.6, 0.12, None), 0.6);
}

#[test]
fn given_a_bar_before_its_delay_then_it_has_not_grown() {
    assert_eq!(grown(0.6, 0.5, Some(0.2)), 0.0);
}

#[test]
fn given_a_bar_past_its_growth_then_it_reaches_its_target() {
    assert_eq!(grown(0.6, 0.03, Some(0.03 + GROW_SECONDS + 1.0)), 0.6);
}
