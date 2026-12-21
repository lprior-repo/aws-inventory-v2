//! wcontainers02 — ECS container waste checks: `low requested memory` and
//! `unscheduled reserved capacity`.
//!
//! Pure, deterministic, table-driven; no I/O. Pricing joins only on proven
//! quantities: resolved per-unit monthly rates are supplied as evidence. A
//! missing, partial, or incomplete-window observation yields
//! [`Classification::NotAssessed`] — never a zero, a negative, or a savings
//! claim. A hygiene flag alone never produces a billing claim: the priced
//! component is the computed monthly delta itself.
//!
//! Each check ID is isolated: an ECS task definition only ever matches the
//! memory check, an ECS service only ever matches the reservation check, and
//! only its own evidence and priced component are emitted.

#[cfg(inventory_verus)]
use vstd::prelude::*;

// The executable types and cores are shared by Cargo and Verus. The Verus
// specifications below describe the same checked operations, not a separate
// unbounded-integer implementation.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    LowRequestedMemory,
    UnscheduledReservedCapacity,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    EcsTaskDefinition,
    EcsService,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observed {
    Known(i128),
    Missing,
    Partial,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupSafety {
    Clear,
    ProtectionEnabled,
    RetentionActive,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerEvidence {
    pub kind: ResourceKind,
    pub requested_mib: Observed,
    pub p95_used_mib: Observed,
    pub task_definition_revision: Observed,
    pub memory_window_complete: bool,
    pub reserved_units: Observed,
    pub assigned_tasks: Observed,
    pub schedule_window_complete: bool,
    pub task_history_complete: bool,
    pub standby: bool,
    /// Reservation protection/retention must be known clear before cleanup candidacy.
    pub cleanup_safety: CleanupSafety,
    pub memory_rate_per_mib_month: Option<i128>,
    pub reserved_unit_rate_per_month: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingRequestedMemory,
    MissingP95Usage,
    MissingTaskDefinitionRevision,
    MissingReservedUnits,
    MissingAssignedTaskCount,
    IncompleteWindow,
    InvalidQuantity,
    InvalidRate,
    MissingUnitRate,
    MissingCleanupSafety,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExclusionReason {
    Standby,
    ProtectionEnabled,
    RetentionPolicyActive,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    Excluded { reason: ExclusionReason },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn checked_mul_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int * right as int
            && left as int * right as int <= i128::MAX as int
    }

    pub open spec fn checked_sub_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int - right as int
            && left as int - right as int <= i128::MAX as int
    }

    pub open spec fn p95_within_25pct(p95: int, requested: int) -> bool {
        p95 * 4 <= requested
    }

    /// Mathematical checked-arithmetic counterpart of the shared memory core.
    pub open spec fn mem_classification_model(ev: ContainerEvidence) -> Classification {
        match ev.requested_mib {
            Observed::Missing => Classification::NotAssessed(NotAssessedReason::MissingRequestedMemory),
            Observed::Partial => Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
            Observed::Known(requested) => {
                if requested < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                } else {
                    match ev.p95_used_mib {
                        Observed::Missing => Classification::NotAssessed(NotAssessedReason::MissingP95Usage),
                        Observed::Partial => Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
                        Observed::Known(p95) => {
                            if p95 < 0 {
                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                            } else {
                                match ev.task_definition_revision {
                                    Observed::Missing => Classification::NotAssessed(NotAssessedReason::MissingTaskDefinitionRevision),
                                    Observed::Partial => Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
                                    Observed::Known(_) => {
                                        if !ev.memory_window_complete {
                                            Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
                                        } else if !checked_sub_fits(requested, p95) {
                                            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                                        } else if !checked_mul_fits(p95, 4) {
                                            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                                        } else {
                                            let delta = requested as int - p95 as int;
                                            if !p95_within_25pct(p95 as int, requested as int) || delta <= 0 {
                                                Classification::BelowThreshold { delta: delta as i128 }
                                            } else {
                                                match ev.memory_rate_per_mib_month {
                                                    None => Classification::NotAssessed(NotAssessedReason::MissingUnitRate),
                                                    Some(rate) => {
                                                        if rate < 0 {
                                                            Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                                        } else if !checked_mul_fits(delta as i128, rate) {
                                                            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                                                        } else {
                                                            Classification::Priced { monthly_savings: (delta * rate as int) as i128 }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Mathematical checked-arithmetic counterpart of the shared reservation core.
    pub open spec fn res_classification_model(ev: ContainerEvidence) -> Classification {
        match ev.reserved_units {
            Observed::Missing => Classification::NotAssessed(NotAssessedReason::MissingReservedUnits),
            Observed::Partial => Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
            Observed::Known(units) => {
                if units < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                } else {
                    match ev.assigned_tasks {
                        Observed::Missing => Classification::NotAssessed(NotAssessedReason::MissingAssignedTaskCount),
                        Observed::Partial => Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
                        Observed::Known(assigned) => {
                            if assigned < 0 {
                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                            } else if !ev.schedule_window_complete || !ev.task_history_complete {
                                Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
                            } else if ev.standby {
                                Classification::Excluded { reason: ExclusionReason::Standby }
                            } else {
                                match ev.cleanup_safety {
                                    CleanupSafety::Clear => {
                                        if units > 0 && assigned == 0 {
                                            match ev.reserved_unit_rate_per_month {
                                                None => Classification::NotAssessed(NotAssessedReason::MissingUnitRate),
                                                Some(rate) => {
                                                    if rate < 0 {
                                                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                                    } else if !checked_mul_fits(units, rate) {
                                                        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                                                    } else {
                                                        Classification::Priced { monthly_savings: (units as int * rate as int) as i128 }
                                                    }
                                                }
                                            }
                                        } else {
                                            Classification::BelowThreshold { delta: assigned }
                                        }
                                    }
                                    CleanupSafety::ProtectionEnabled => Classification::Excluded { reason: ExclusionReason::ProtectionEnabled },
                                    CleanupSafety::RetentionActive => Classification::Excluded { reason: ExclusionReason::RetentionPolicyActive },
                                    CleanupSafety::Unknown => Classification::NotAssessed(NotAssessedReason::MissingCleanupSafety),
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub open spec fn classification_model(check: CheckId, ev: ContainerEvidence) -> Classification {
        match check {
            CheckId::LowRequestedMemory => {
                if ev.kind != ResourceKind::EcsTaskDefinition {
                    Classification::NotEligible
                } else {
                    mem_classification_model(ev)
                }
            }
            CheckId::UnscheduledReservedCapacity => {
                if ev.kind != ResourceKind::EcsService {
                    Classification::NotEligible
                } else {
                    res_classification_model(ev)
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_mul_fits(left, right),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
fn checked_mul_i128(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_sub_fits(left, right),
    result.is_some() ==> result->Some_0 as int == left as int - right as int,
))]
fn checked_sub_i128(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

/// Table row specifying the identity and evidence contract for one policy.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckSpec {
    pub id: CheckId,
    pub stable_id: &'static str,
    pub eligible_kind: ResourceKind,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub threshold: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

/// Public policy table; classification uses the same check IDs and predicates.
#[cfg(not(inventory_verus))]
pub const CHECKS: [CheckSpec; 2] = [
    CheckSpec {
        id: CheckId::LowRequestedMemory,
        stable_id: "wcontainers02.low_requested_memory",
        eligible_kind: ResourceKind::EcsTaskDefinition,
        aws_source: "ECS task definition revision and CloudWatch Container Insights p95 memory metric",
        units: "MiB request/usage; resolved USD per MiB-month rate",
        signal: "p95 memory usage <= 25% of request over a complete window",
        threshold: "p95 * 4 <= request; request - p95 > 0",
        lookback: "30 consecutive days for the same active task-definition revision",
        exclusions: "other kinds, missing/partial revision or p95, incomplete window, invalid quantity",
        remediation: "right-size the task definition memory request after workload review",
    },
    CheckSpec {
        id: CheckId::UnscheduledReservedCapacity,
        stable_id: "wcontainers02.unscheduled_reserved_capacity",
        eligible_kind: ResourceKind::EcsService,
        aws_source: "ECS service reservations plus task placement/scheduling history",
        units: "reserved task-capacity units; resolved USD per unit-month rate",
        signal: "positive reserved units and zero assigned tasks over complete schedule and task history with cleanup safety observed",
        threshold: "reserved units > 0; assigned tasks = 0",
        lookback: "30 consecutive days of complete service scheduling and task history",
        exclusions: "other kinds, missing counts, incomplete window, standby, protection-enabled or retention-held reservations; unknown cleanup safety",
        remediation: "review planned workloads before releasing unused reservation capacity",
    },
];

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::LowRequestedMemory => "wcontainers02.low_requested_memory",
            CheckId::UnscheduledReservedCapacity => "wcontainers02.unscheduled_reserved_capacity",
        }
    }
}

/// Classify one subject against one check. The kind gate isolates each ID.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classification_model(check, ev)))]
pub fn classify(check: CheckId, ev: ContainerEvidence) -> Classification {
    match check {
        CheckId::LowRequestedMemory => {
            if ev.kind != ResourceKind::EcsTaskDefinition {
                return Classification::NotEligible;
            }
            mem_classify(ev)
        }
        CheckId::UnscheduledReservedCapacity => {
            if ev.kind != ResourceKind::EcsService {
                return Classification::NotEligible;
            }
            res_classify(ev)
        }
    }
}

/// Low requested memory: p95 usage at or below 25% of the request over a
/// complete window, priced as (request − p95) × the proven per-MiB rate.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == mem_classification_model(ev)))]
fn mem_classify(ev: ContainerEvidence) -> Classification {
    let requested = match ev.requested_mib {
        Observed::Known(v) => v,
        Observed::Missing => {
            return Classification::NotAssessed(NotAssessedReason::MissingRequestedMemory);
        }
        Observed::Partial => {
            return Classification::NotAssessed(NotAssessedReason::IncompleteWindow);
        }
    };
    if requested < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let p95 = match ev.p95_used_mib {
        Observed::Known(v) => v,
        Observed::Missing => {
            return Classification::NotAssessed(NotAssessedReason::MissingP95Usage);
        }
        Observed::Partial => {
            return Classification::NotAssessed(NotAssessedReason::IncompleteWindow);
        }
    };
    if p95 < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    match ev.task_definition_revision {
        Observed::Missing => {
            return Classification::NotAssessed(NotAssessedReason::MissingTaskDefinitionRevision);
        }
        Observed::Partial => {
            return Classification::NotAssessed(NotAssessedReason::IncompleteWindow);
        }
        Observed::Known(_) => {}
    }
    if !ev.memory_window_complete {
        return Classification::NotAssessed(NotAssessedReason::IncompleteWindow);
    }
    let delta = match checked_sub_i128(requested, p95) {
        Some(d) => d,
        None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    let scaled = match checked_mul_i128(p95, 4) {
        Some(s) => s,
        None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    if scaled > requested || delta <= 0 {
        return Classification::BelowThreshold { delta };
    }
    match ev.memory_rate_per_mib_month {
        None => Classification::NotAssessed(NotAssessedReason::MissingUnitRate),
        Some(rate) => {
            if rate < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidRate);
            }
            match checked_mul_i128(delta, rate) {
                Some(savings) => Classification::Priced {
                    monthly_savings: savings,
                },
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            }
        }
    }
}

/// Unscheduled reserved capacity: reserved units with zero assigned tasks over
/// complete schedule and task history, priced as units × the proven unit rate.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == res_classification_model(ev)))]
fn res_classify(ev: ContainerEvidence) -> Classification {
    match ev.reserved_units {
        Observed::Missing => Classification::NotAssessed(NotAssessedReason::MissingReservedUnits),
        Observed::Partial => Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
        Observed::Known(units) => {
            if units < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            match ev.assigned_tasks {
                Observed::Missing => {
                    Classification::NotAssessed(NotAssessedReason::MissingAssignedTaskCount)
                }
                Observed::Partial => {
                    Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
                }
                Observed::Known(assigned) => {
                    if assigned < 0 {
                        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
                    }
                    if !ev.schedule_window_complete || !ev.task_history_complete {
                        return Classification::NotAssessed(NotAssessedReason::IncompleteWindow);
                    }
                    if ev.standby {
                        return Classification::Excluded {
                            reason: ExclusionReason::Standby,
                        };
                    }
                    match ev.cleanup_safety {
                        CleanupSafety::ProtectionEnabled => {
                            return Classification::Excluded {
                                reason: ExclusionReason::ProtectionEnabled,
                            };
                        }
                        CleanupSafety::RetentionActive => {
                            return Classification::Excluded {
                                reason: ExclusionReason::RetentionPolicyActive,
                            };
                        }
                        CleanupSafety::Unknown => {
                            return Classification::NotAssessed(
                                NotAssessedReason::MissingCleanupSafety,
                            );
                        }
                        CleanupSafety::Clear => {}
                    }
                    if units > 0 && assigned == 0 {
                        return match ev.reserved_unit_rate_per_month {
                            None => Classification::NotAssessed(NotAssessedReason::MissingUnitRate),
                            Some(rate) => {
                                if rate < 0 {
                                    return Classification::NotAssessed(
                                        NotAssessedReason::InvalidRate,
                                    );
                                }
                                match checked_mul_i128(units, rate) {
                                    Some(savings) => Classification::Priced {
                                        monthly_savings: savings,
                                    },
                                    None => Classification::NotAssessed(
                                        NotAssessedReason::ArithmeticOverflow,
                                    ),
                                }
                            }
                        };
                    }
                    Classification::BelowThreshold { delta: assigned }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory_ev(requested: i128, p95: Observed, rate: Option<i128>) -> ContainerEvidence {
        ContainerEvidence {
            kind: ResourceKind::EcsTaskDefinition,
            requested_mib: Observed::Known(requested),
            p95_used_mib: p95,
            task_definition_revision: Observed::Known(7),
            memory_window_complete: true,
            reserved_units: Observed::Missing,
            assigned_tasks: Observed::Missing,
            schedule_window_complete: false,
            task_history_complete: false,
            standby: false,
            cleanup_safety: CleanupSafety::Clear,
            memory_rate_per_mib_month: rate,
            reserved_unit_rate_per_month: None,
        }
    }

    fn service_ev(units: i128, assigned: Observed, rate: Option<i128>) -> ContainerEvidence {
        ContainerEvidence {
            kind: ResourceKind::EcsService,
            requested_mib: Observed::Missing,
            p95_used_mib: Observed::Missing,
            task_definition_revision: Observed::Missing,
            memory_window_complete: false,
            reserved_units: Observed::Known(units),
            assigned_tasks: assigned,
            schedule_window_complete: true,
            task_history_complete: true,
            standby: false,
            cleanup_safety: CleanupSafety::Clear,
            memory_rate_per_mib_month: None,
            reserved_unit_rate_per_month: rate,
        }
    }

    // ---- low requested memory: priced / near-miss / insufficient ----

    #[test]
    fn memory_priced_at_exact_25pct() {
        // Request 1024 MiB, p95 256 MiB => 256*4 == 1024, delta 768, rate 1.
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Known(256), Some(1)),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 768
            }
        );
    }

    #[test]
    fn memory_near_miss_one_mib_over_25pct() {
        // p95 257 => 257*4 = 1028 > 1024 => BelowThreshold, delta 767.
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Known(257), Some(1)),
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 767 });
    }

    #[test]
    fn memory_priced_scales_with_rate() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Known(128), Some(3)),
        );
        // delta 896, 128*4 = 512 <= 1024 => Priced 896*3 = 2688.
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 2688
            }
        );
    }

    #[test]
    fn memory_zero_delta_never_prices() {
        // Request 0, p95 0: predicate holds but delta is zero => no claim.
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(0, Observed::Known(0), Some(5)),
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 0 });
    }

    #[test]
    fn memory_missing_p95_is_not_assessed() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Missing, Some(1)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingP95Usage)
        );
    }

    #[test]
    fn memory_partial_p95_is_not_assessed() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Partial, Some(1)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
        );
    }

    #[test]
    fn memory_missing_revision_is_not_assessed() {
        let mut ev = memory_ev(1024, Observed::Known(256), Some(1));
        ev.task_definition_revision = Observed::Missing;
        assert_eq!(
            classify(CheckId::LowRequestedMemory, ev),
            Classification::NotAssessed(NotAssessedReason::MissingTaskDefinitionRevision)
        );
    }

    #[test]
    fn memory_incomplete_window_is_not_assessed() {
        let mut ev = memory_ev(1024, Observed::Known(256), Some(1));
        ev.memory_window_complete = false;
        assert_eq!(
            classify(CheckId::LowRequestedMemory, ev),
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
        );
    }

    #[test]
    fn memory_missing_rate_is_not_assessed_not_priced_at_guess() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Known(256), None),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingUnitRate)
        );
    }

    #[test]
    fn memory_negative_requested_is_invalid_quantity() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(-5, Observed::Known(1), Some(1)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn memory_negative_p95_is_invalid_quantity() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Known(-1), Some(1)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn memory_negative_rate_is_invalid_rate_not_savings() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Known(256), Some(-1)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn memory_overflow_is_not_assessed_not_panicked() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(i128::MAX, Observed::Known(i128::MAX / 2 + 1), Some(1)),
        );
        // p95 * 4 overflows i128 => ArithmeticOverflow, never a panic.
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn memory_savings_overflow_is_not_assessed() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(i128::MAX, Observed::Known(1), Some(i128::MAX / 2)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    // ---- unscheduled reserved capacity ----

    #[test]
    fn reserved_priced_when_zero_assigned_over_complete_window() {
        // 3 units, zero assigned tasks, complete schedule+history, rate 10.
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(3, Observed::Known(0), Some(10)),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 30
            }
        );
    }

    #[test]
    fn reserved_one_assigned_task_is_below_threshold() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(3, Observed::Known(1), Some(10)),
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 1 });
    }

    #[test]
    fn reserved_zero_units_never_prices() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(0, Observed::Known(0), Some(10)),
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 0 });
    }

    #[test]
    fn reserved_incomplete_schedule_is_not_assessed() {
        let mut ev = service_ev(3, Observed::Known(0), Some(10));
        ev.schedule_window_complete = false;
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, ev),
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
        );
    }

    #[test]
    fn reserved_incomplete_task_history_is_not_assessed() {
        let mut ev = service_ev(3, Observed::Known(0), Some(10));
        ev.task_history_complete = false;
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, ev),
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
        );
    }

    #[test]
    fn reserved_missing_assigned_count_is_not_assessed() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(3, Observed::Missing, Some(10)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingAssignedTaskCount)
        );
    }

    #[test]
    fn reserved_missing_units_is_not_assessed() {
        let mut ev = service_ev(3, Observed::Known(0), Some(10));
        ev.reserved_units = Observed::Missing;
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, ev),
            Classification::NotAssessed(NotAssessedReason::MissingReservedUnits)
        );
    }

    #[test]
    fn reserved_standby_is_excluded_without_pricing() {
        let mut ev = service_ev(3, Observed::Known(0), Some(10));
        ev.standby = true;
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, ev),
            Classification::Excluded {
                reason: ExclusionReason::Standby
            }
        );
    }

    #[test]
    fn reserved_missing_rate_is_not_assessed() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(3, Observed::Known(0), None),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingUnitRate)
        );
    }

    #[test]
    fn reserved_negative_units_is_invalid_quantity() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(-2, Observed::Known(0), Some(10)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn reserved_negative_rate_is_invalid_rate() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(3, Observed::Known(0), Some(-10)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn reserved_savings_overflow_is_not_assessed() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(i128::MAX, Observed::Known(0), Some(2)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    // ---- isolation, idempotence, stable IDs ----

    #[test]
    fn kind_isolates_each_check() {
        // Task definition subject against the reservation check.
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            memory_ev(1024, Observed::Known(256), Some(1)),
        );
        assert_eq!(c, Classification::NotEligible);
        // Service subject against the memory check.
        let c = classify(
            CheckId::LowRequestedMemory,
            service_ev(3, Observed::Known(0), Some(10)),
        );
        assert_eq!(c, Classification::NotEligible);
    }

    #[test]
    fn classify_is_idempotent_no_double_counting() {
        let ev = memory_ev(1024, Observed::Known(256), Some(1));
        let a = classify(CheckId::LowRequestedMemory, ev);
        let b = classify(CheckId::LowRequestedMemory, ev);
        assert_eq!(a, b);
        let ev2 = service_ev(3, Observed::Known(0), Some(10));
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, ev2),
            classify(CheckId::UnscheduledReservedCapacity, ev2)
        );
    }

    #[test]
    fn each_subject_prices_only_its_own_id() {
        // A task definition that prices memory never prices reservation.
        let ev = memory_ev(1024, Observed::Known(256), Some(1));
        assert_eq!(
            classify(CheckId::LowRequestedMemory, ev),
            Classification::Priced {
                monthly_savings: 768
            }
        );
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, ev),
            Classification::NotEligible
        );
        // A service that prices reservation never prices memory.
        let ev2 = service_ev(3, Observed::Known(0), Some(10));
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, ev2),
            Classification::Priced {
                monthly_savings: 30
            }
        );
        assert_eq!(
            classify(CheckId::LowRequestedMemory, ev2),
            Classification::NotEligible
        );
    }

    #[test]
    fn policy_table_has_separate_evidenced_ids() {
        let [memory, reservation] = CHECKS;
        assert_eq!(memory.id, CheckId::LowRequestedMemory);
        assert_eq!(memory.eligible_kind, ResourceKind::EcsTaskDefinition);
        assert!(memory.aws_source.contains("CloudWatch"));
        assert!(memory.lookback.contains("30 consecutive days"));
        assert_eq!(reservation.id, CheckId::UnscheduledReservedCapacity);
        assert_eq!(reservation.eligible_kind, ResourceKind::EcsService);
        assert!(reservation.aws_source.contains("scheduling history"));
        assert!(reservation.exclusions.contains("standby"));
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(
            CheckId::LowRequestedMemory.as_str(),
            "wcontainers02.low_requested_memory"
        );
        assert_eq!(
            CheckId::UnscheduledReservedCapacity.as_str(),
            "wcontainers02.unscheduled_reserved_capacity"
        );
    }
}

#[cfg(kani)]
#[path = "wcontainers02/kani_proofs.rs"]
mod kani_proofs;

#[cfg(not(inventory_verus))]
#[path = "wcontainers02/savings.rs"]
pub mod savings;
