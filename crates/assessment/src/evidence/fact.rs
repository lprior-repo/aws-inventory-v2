#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoverageClass {
    Fresh,
    Stale,
    Partial,
    NoCoverage,
    Unreadable,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReasonCode {
    FieldAbsent,
    PartialCoverage,
    StaleWindow,
    SourceUnreadable,
    RuleVersionMismatch,
    SuppressionExpired,
    None,
}
