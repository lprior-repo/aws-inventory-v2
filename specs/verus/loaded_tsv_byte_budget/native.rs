#![forbid(unsafe_code)]

mod tsv_budget;
mod tsv_budget_inclusive;

#[derive(Default)]
pub struct Row {
    account: String,
    region: String,
    kind: String,
    id: String,
    name: String,
    key: String,
    first_seen_ms: Option<i64>,
    last_changed_ms: Option<i64>,
    tags: Vec<Tag>,
}

struct Tag {
    key: String,
    value: String,
}

include!("exporter.rs");

#[test]
fn production_guard_matches_each_reached_tlc_decision() {
    let cases: &[(usize, usize, usize, bool)] = include!("cases.rs");
    for &(used, next, cap, reject) in cases {
        assert_eq!(
            tsv_budget::exceeds(used, next, cap),
            reject,
            "{used}+{next}>{cap}"
        );
    }
}

#[test]
fn inclusive_mutant_disagrees_on_exactly_the_accepted_exact_fills() {
    let cases: &[(usize, usize, usize, bool)] = include!("cases.rs");
    let mut differences = 0;
    for &(used, next, cap, reject) in cases {
        let differs = tsv_budget_inclusive::exceeds(used, next, cap) != reject;
        assert_eq!(differs, !reject && used.checked_add(next) == Some(cap));
        differences += usize::from(differs);
    }
    assert!(differences > 0, "TLC exact-fill cases must kill the mutant");
}

#[test]
fn exporter_writes_complete_utf8_rows_only_when_they_fit() {
    let header =
        "account\tregion\tkind\tid\tname\tresource_key\tfirst_seen_ms\tlast_changed_ms\ttags\n";
    let line = "\t\t\t\t雪 \t\t\t\t\n";
    let rows = [
        Row {
            name: "雪\t".into(),
            ..Row::default()
        },
        Row::default(),
    ];
    let cap = header.len() + line.len();
    assert_eq!(
        export_loaded_tsv_bounded(&rows, cap),
        (format!("{header}{line}"), 1)
    );
    assert_eq!(
        export_loaded_tsv_bounded(&rows, cap - 1),
        (header.into(), 0)
    );
}

#[test]
fn saturation_preserves_the_strict_cap_at_machine_boundaries() {
    let max = usize::MAX;
    assert!(!tsv_budget::exceeds(0, 0, 0));
    assert!(!tsv_budget::exceeds(max - 1, 1, max));
    assert!(!tsv_budget::exceeds(max, 1, max));
    assert!(!tsv_budget::exceeds(max - 2, 1, max - 1));
    assert!(tsv_budget::exceeds(max - 1, 1, max - 1));
    assert!(tsv_budget::exceeds(max, max, max - 1));
}
