use super::*;

#[test]
fn actionable_filter_keeps_every_non_complete_outcome() {
    for outcome in [
        "partial",
        "inaccessible",
        "unsupported",
        "failed",
        "unobserved",
    ] {
        assert!(OutcomeFilter::Actionable.matches(outcome));
    }
    assert!(!OutcomeFilter::Actionable.matches("complete"));
    assert!(OutcomeFilter::All.matches("complete"));
}

#[test]
fn outcome_breakdown_covers_each_stored_outcome() {
    let counts = ScopeOutcomeCounts {
        complete: 1,
        partial: 2,
        inaccessible: 3,
        unsupported: 4,
        failed: 5,
        unobserved: 6,
    };
    assert_eq!(outcome_count(counts, OutcomeFilter::Complete), 1);
    assert_eq!(outcome_count(counts, OutcomeFilter::Partial), 2);
    assert_eq!(outcome_count(counts, OutcomeFilter::Inaccessible), 3);
    assert_eq!(outcome_count(counts, OutcomeFilter::Unsupported), 4);
    assert_eq!(outcome_count(counts, OutcomeFilter::Failed), 5);
    assert_eq!(outcome_count(counts, OutcomeFilter::Unobserved), 6);
    assert_eq!(outcome_count(counts, OutcomeFilter::All), 0);
}
