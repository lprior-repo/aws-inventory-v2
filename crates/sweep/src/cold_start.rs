use inventory_core::catalog::runtime::{CallablePlan, PlanScope};

const MAX_WEIGHTED_DEPENDENTS: usize = 8;

#[must_use]
pub fn cold_start_cost(plan: &CallablePlan<'_>, dependents: usize) -> u64 {
    let pagination = if plan.pagination().tokens.is_empty() {
        0
    } else {
        let token_cost = match u64::try_from(plan.pagination().tokens.len().min(4)) {
            Ok(count) => count.saturating_mul(6),
            Err(_) => u64::MAX,
        };
        let page_size = plan
            .pagination()
            .max_page_size
            .or_else(|| plan.pagination().page_size.as_ref().map(|size| size.max));
        24_u64
            .saturating_add(token_cost)
            .saturating_add(match page_size {
                Some(size) if size <= 100 => 24,
                Some(size) if size <= 500 => 12,
                Some(_) => 16,
                None => 8,
            })
    };
    let dependent_cost = match u64::try_from(dependents.min(MAX_WEIGHTED_DEPENDENTS)) {
        Ok(count) => count.saturating_mul(12),
        Err(_) => u64::MAX,
    };
    let scope_cost = match plan.scope() {
        PlanScope::Region => 8,
        PlanScope::Account => 3,
        PlanScope::HomeRegion => 5,
    };
    let quota_cost = crate::bucket::throttle_spacing(plan).map_or_else(
        || u64::from(plan.explicit_quota_group().is_some()).saturating_mul(6),
        |interval| u64::try_from(interval.as_millis()).map_or(48, |ms| ms.min(48)),
    );
    pagination
        .saturating_add(dependent_cost)
        .saturating_add(scope_cost)
        .saturating_add(quota_cost)
}

pub(crate) const COLD_START_PRIORITY_THRESHOLD: u64 = 52;
