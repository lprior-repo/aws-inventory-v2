use inventory_core::inventory::ScopeKey;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnobservedScope {
    pub scope: ScopeKey,
    pub last_observed_ms: i64,
    pub age_ms: i64,
}
