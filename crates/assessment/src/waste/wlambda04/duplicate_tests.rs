use super::consumer_tests::{evidence, finding_for, resource, view};
use super::{
    CheckId, Classification, FunctionClass, LambdaAssessment, LambdaBinding, LambdaInput,
    LambdaPolicy, LambdaRates, NotAssessedReason, assess_lambda, assess_lambda_bound,
    assess_lambda_savings_csv,
};
use crate::evidence::view::AssessmentView;
use crate::report::csv::savings::SAVINGS_CSV_HEADER;
use crate::report::redaction::{RedactionPolicy, share_view};
use inventory_core::inventory::{ResourceId, ResourceKey};

fn rates() -> LambdaRates {
    LambdaRates::resolved(1_000 * 10_000)
}

fn current_binding(view: &AssessmentView<'_>) -> LambdaBinding {
    match view.findings().next() {
        Some(finding) => LambdaBinding::from_finding(finding),
        None => unreachable!("the fixture view has one finding"),
    }
}

fn disagreeing_rows(valid: &LambdaInput) -> Vec<(&'static str, LambdaInput)> {
    let changed = |change: fn(&mut LambdaInput)| {
        let mut row = valid.clone();
        change(&mut row);
        row
    };
    vec![
        (
            "not assessed",
            changed(|row| row.evidence.retries_observed = None),
        ),
        (
            "not eligible",
            changed(|row| row.evidence.retries_observed = Some(false)),
        ),
        (
            "other function class",
            changed(|row| row.evidence.function_class = FunctionClass::Other),
        ),
        (
            "below threshold",
            changed(|row| row.evidence.retry_gb_seconds = Some(0)),
        ),
        (
            "lower price",
            changed(|row| row.evidence.retry_gb_seconds = Some(9_999)),
        ),
        (
            "same price, different count",
            changed(|row| row.evidence.retry_count = 999),
        ),
        ("invalid period", changed(|row| row.binding.period = 29)),
        (
            "invalid evidence reference",
            changed(|row| row.binding.evidence_reference = [99; 32]),
        ),
        (
            "invalid identity",
            changed(|row| row.evidence.deployed_identity = Some([99; 32])),
        ),
        (
            "below threshold with invalid binding",
            changed(|row| {
                row.evidence.retry_gb_seconds = Some(0);
                row.binding.stable_id = [98; 32];
            }),
        ),
    ]
}

fn assert_conflict(assessment: &LambdaAssessment, case: &str) {
    let classifications: Vec<_> = assessment
        .items()
        .iter()
        .map(|item| item.classification)
        .collect();
    assert_eq!(
        classifications,
        [Classification::NotAssessed(
            NotAssessedReason::ConflictingDuplicate
        )],
        "{case}"
    );
    assert!(assessment.publication().is_empty(), "{case}");
    assert_eq!(assessment.priced_total_window_savings(), 0, "{case}");
}

fn permutations(rows: [&LambdaInput; 3]) -> [[LambdaInput; 3]; 6] {
    let [a, b, c] = rows.map(Clone::clone);
    [
        [a.clone(), b.clone(), c.clone()],
        [a.clone(), c.clone(), b.clone()],
        [b.clone(), a.clone(), c.clone()],
        [b.clone(), c.clone(), a.clone()],
        [c.clone(), a.clone(), b.clone()],
        [c, b, a],
    ]
}

#[test]
fn disagreeing_duplicates_conflict_identically_in_every_order() {
    let key = resource();
    let finding = finding_for(CheckId::HighRetrySpend);
    let view = view(&finding, &key);
    let valid = LambdaInput {
        check: CheckId::HighRetrySpend,
        resource: key.clone(),
        evidence: evidence(),
        binding: current_binding(&view),
    };
    let redaction = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let Ok(report) = share_view(&view, &redaction) else {
        unreachable!("the fixture view is share-safe");
    };
    let policy = LambdaPolicy::default_policy();
    let assess_both = |rows: &[LambdaInput], case: &str| {
        let unbound = assess_lambda(rows, policy, rates());
        let bound = assess_lambda_bound(&view, rows, policy, rates());
        assert_conflict(&unbound, case);
        assert_conflict(&bound, case);
        assert_eq!(
            assess_lambda_savings_csv(&view, &report, rows, policy, rates()).as_deref(),
            Ok(SAVINGS_CSV_HEADER),
            "{case}"
        );
        (unbound, bound)
    };

    let rows = disagreeing_rows(&valid);
    for (case, other) in &rows {
        let forward = assess_both(&[valid.clone(), other.clone()], case);
        let reversed = assess_both(&[other.clone(), valid.clone()], case);
        assert_eq!(forward, reversed, "{case}");
        for repeated in permutations([&valid, other, &valid]) {
            assert_eq!(assess_both(&repeated, case), forward, "{case}");
        }
        for (third_case, third) in &rows {
            let situation = ThirdDuplicate {
                valid: &valid,
                other,
                third,
                case,
                third_case,
            };
            assert_third_duplicate_order_independence(&assess_both, &situation);
        }
    }
}

struct ThirdDuplicate<'a> {
    valid: &'a LambdaInput,
    other: &'a LambdaInput,
    third: &'a LambdaInput,
    case: &'a str,
    third_case: &'a str,
}

fn assert_third_duplicate_order_independence(
    assess_both: &impl Fn(&[LambdaInput], &str) -> (LambdaAssessment, LambdaAssessment),
    situation: &ThirdDuplicate<'_>,
) {
    if situation.third == situation.other {
        return;
    }
    let inner_case = format!("{} + {}", situation.case, situation.third_case);
    let results = permutations([situation.valid, situation.other, situation.third])
        .map(|item_rows| assess_both(&item_rows, &inner_case));
    assert!(
        results
            .array_windows::<2>()
            .all(|[left, right]| left == right),
        "{inner_case}"
    );
}

#[test]
fn exact_duplicates_keep_the_single_row_result_for_every_classification() {
    let key = resource();
    let finding = finding_for(CheckId::HighRetrySpend);
    let view = view(&finding, &key);
    let valid = LambdaInput {
        check: CheckId::HighRetrySpend,
        resource: key.clone(),
        evidence: evidence(),
        binding: current_binding(&view),
    };
    let policy = LambdaPolicy::default_policy();
    let mut rows = disagreeing_rows(&valid);
    rows.push(("valid", valid));
    for (case, row) in rows {
        let single = [row.clone()];
        let repeated = [row.clone(), row.clone(), row];
        assert_eq!(
            assess_lambda(&repeated, policy, rates()),
            assess_lambda(&single, policy, rates()),
            "{case}"
        );
        assert_eq!(
            assess_lambda_bound(&view, &repeated, policy, rates()),
            assess_lambda_bound(&view, &single, policy, rates()),
            "{case}"
        );
    }
}

#[test]
fn a_conflict_keeps_first_seen_order_and_leaves_other_subjects_priced() {
    let key = resource();
    let finding = finding_for(CheckId::HighRetrySpend);
    let view = view(&finding, &key);
    let binding = current_binding(&view);
    let row = |id: &str| LambdaInput {
        check: CheckId::HighRetrySpend,
        resource: ResourceKey {
            id: match ResourceId::parse(id) {
                Ok(resolved_id) => resolved_id,
                Err(error) => unreachable!("fixture function id: {error}"),
            },
            ..key.clone()
        },
        evidence: evidence(),
        binding: binding.clone(),
    };
    let mut conflicting = row("b-fn");
    conflicting.evidence.retries_observed = None;
    let assessment = assess_lambda(
        &[row("c-fn"), row("b-fn"), row("a-fn"), conflicting],
        LambdaPolicy::default_policy(),
        rates(),
    );
    let ids: Vec<_> = assessment
        .items()
        .iter()
        .map(|item| item.input.resource.id.as_str())
        .collect();
    assert_eq!(ids, ["c-fn", "b-fn", "a-fn"]);
    let published: Vec<_> = assessment
        .publication()
        .iter()
        .map(|item| item.input.resource.id.as_str())
        .collect();
    assert_eq!(published, ["c-fn", "a-fn"]);
    assert_eq!(assessment.priced_total_window_savings(), 20_000_000);
}
