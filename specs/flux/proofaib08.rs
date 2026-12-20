#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/finance/cost_explorer_adapter/decision.rs"]
mod cost_explorer_decision;

#[flux::sig(fn(has_next_page: bool, points_empty: bool) -> cost_explorer_decision::CoverageStatus[if has_next_page { 1 } else if points_empty { 2 } else { 0 }])]
pub fn coverage_preserves_production_status(
    has_next_page: bool,
    points_empty: bool,
) -> cost_explorer_decision::CoverageStatus {
    cost_explorer_decision::coverage_status(has_next_page, points_empty)
}

#[flux::sig(fn() -> bool[true])]
pub fn periods_at_limit_accepted() -> bool {
    cost_explorer_decision::period_count_within_limit(cost_explorer_decision::MAX_CE_PERIODS)
}

#[flux::sig(fn() -> bool[false])]
pub fn periods_over_limit_rejected() -> bool {
    cost_explorer_decision::period_count_within_limit(cost_explorer_decision::MAX_CE_PERIODS + 1)
}

#[flux::sig(fn() -> bool[true])]
pub fn groups_at_limit_accepted() -> bool {
    cost_explorer_decision::group_count_within_limit(
        cost_explorer_decision::MAX_CE_GROUPS_PER_PERIOD,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn groups_over_limit_rejected() -> bool {
    cost_explorer_decision::group_count_within_limit(
        cost_explorer_decision::MAX_CE_GROUPS_PER_PERIOD + 1,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn dimensions_at_limit_accepted() -> bool {
    cost_explorer_decision::dimension_count_within_limit(cost_explorer_decision::MAX_CE_DIMENSIONS)
}

#[flux::sig(fn() -> bool[false])]
pub fn dimensions_over_limit_rejected() -> bool {
    cost_explorer_decision::dimension_count_within_limit(
        cost_explorer_decision::MAX_CE_DIMENSIONS + 1,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn metrics_at_limit_accepted() -> bool {
    cost_explorer_decision::metric_count_within_limit(
        cost_explorer_decision::MAX_CE_METRICS_PER_GROUP,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn metrics_over_limit_rejected() -> bool {
    cost_explorer_decision::metric_count_within_limit(
        cost_explorer_decision::MAX_CE_METRICS_PER_GROUP + 1,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn amount_bytes_at_limit_accepted() -> bool {
    cost_explorer_decision::amount_bytes_within_limit(cost_explorer_decision::MAX_CE_AMOUNT_BYTES)
}

#[flux::sig(fn() -> bool[false])]
pub fn amount_bytes_over_limit_rejected() -> bool {
    cost_explorer_decision::amount_bytes_within_limit(
        cost_explorer_decision::MAX_CE_AMOUNT_BYTES + 1,
    )
}
