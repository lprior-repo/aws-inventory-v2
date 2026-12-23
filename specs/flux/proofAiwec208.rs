#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wec208/decision.rs"]
mod decision;

#[flux::sig(fn() -> bool[true])]
pub fn exact_check_id_is_stable() -> bool {
    decision::CheckId::UnscopedSavingsPlanCoverage.finding_rule_id()
        == b"ec2.unscoped_savings_plan_coverage"
}

#[flux::sig(fn(value: &str) -> bool{result: result == (value.len() > 0)})]
pub fn nonempty_subject_is_required(value: &str) -> bool {
    decision::text_is_present(value)
}

#[flux::sig(fn(hours: i128) -> bool{result: result == (hours == 0)})]
pub fn production_zero_usage_boundary(hours: i128) -> bool {
    decision::eligible_usage_is_zero(hours)
}
