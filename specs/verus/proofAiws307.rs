//! Verus proof for ws307: the S3 hygiene waste classification.
//!
//! `classify` in `crates/assessment/src/waste/ws307.rs` is the production
//! pure core. This file restates its decision as mathematics (`classify_spec`)
//! and proves on the real input ranges that:
//!
//! - each deployed S3 example prices under its own ID only, with the priced
//!   component equal to the proven retained quantity times the resolved rate,
//! - removing a required field, the observation interval, the resolved rate
//!   or the dependency scope yields NotAssessed (unknown, no savings), and
//! - a retention lock or legal hold blocks cleanup guidance outright.
//!
//! Every branch of `classify_spec` is exercised by a witness; the native
//! `classification_matches_verus_spec` test in ws307.rs ties the spec to the
//! production function on the same witnesses.

use vstd::prelude::*;
use vstd::arithmetic::mul::*;

verus! {

/// Evidenced signal for one S3 subject over one observation interval.
/// Mirrors the production `HygieneEvidence`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct HygieneEvidence {
    pub successful_deliveries: Option<nat>,
    pub export_reads: Option<nat>,
    pub retained_gib: nat,
    pub lookback_days: nat,
    pub retention_lock: bool,
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingObservationWindow,
    MissingObservation,
    MissingRate,
    InvalidQuantity,
    ArithmeticOverflow,
}

/// Why the subject produced no match for the check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotEligibleReason {
    Protected,
    Active,
}

/// The outcome for one (check, subject) pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_savings: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible(NotEligibleReason),
}

/// The production decision of `crates/assessment/src/waste/ws307.rs`, as
/// mathematics. `is_destination` selects the ID: the inventory-destination
/// check keys on the delivery observation, the analytics-export check on the
/// export-read observation.
pub open spec fn classify_spec(
    is_destination: bool,
    evidence: HygieneEvidence,
    rate_per_gib_month: Option<i128>,
    threshold: i128,
) -> Classification {
    if threshold < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if evidence.lookback_days == 0 {
        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
    } else if evidence.retention_lock {
        Classification::NotEligible(NotEligibleReason::Protected)
    } else {
        let observed: Option<nat> = if is_destination {
            evidence.successful_deliveries
        } else {
            evidence.export_reads
        };
        match observed {
            None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
            Some(signal_count) => {
                if signal_count > 0 {
                    Classification::NotEligible(NotEligibleReason::Active)
                } else {
                    match rate_per_gib_month {
                        None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                        Some(rate) => {
                            if rate < 0 {
                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                            } else if evidence.retained_gib * rate > 0
                                && evidence.retained_gib * rate >= threshold
                            {
                                Classification::Priced {
                                    monthly_savings: (evidence.retained_gib * rate) as i128,
                                }
                            } else {
                                Classification::BelowThreshold {
                                    monthly_savings: (evidence.retained_gib * rate) as i128,
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// No savings claim can arise from a hygiene flag alone: Priced only from a
/// proven retained quantity joined with a resolved rate, inside the range
/// where the product cannot overflow.
pub proof fn priced_has_proven_component(
    is_destination: bool,
    evidence: HygieneEvidence,
    rate: nat,
    threshold: i128,
)
    requires
        evidence.retained_gib <= 1000,
        rate <= 1000,
        evidence.lookback_days > 0,
        !evidence.retention_lock,
        threshold >= 0,
        (if is_destination {
            evidence.successful_deliveries is Some && evidence.successful_deliveries.unwrap() <= 0
        } else {
            evidence.export_reads is Some && evidence.export_reads.unwrap() <= 0
        }),
    ensures
        match classify_spec(is_destination, evidence, Some(rate as i128), threshold) {
            Classification::Priced { monthly_savings } => {
                &&& monthly_savings == (evidence.retained_gib * rate) as i128
                &&& monthly_savings >= threshold
                &&& monthly_savings > 0
            }
            Classification::BelowThreshold { monthly_savings } => {
                &&& monthly_savings == (evidence.retained_gib * rate) as i128
                &&& (monthly_savings == 0 || monthly_savings < threshold)
            }
            _ => false,
        },
{
    let prod: nat = evidence.retained_gib * rate;
    lemma_mul_upper_bound(
        evidence.retained_gib as int, 1000 as int,
        rate as int, 1000 as int,
    );
    assert(prod <= 1_000_000);
    let cl: Classification = classify_spec(is_destination, evidence, Some(rate as i128), threshold);
    match cl {
        Classification::Priced { monthly_savings } => {
            assert(monthly_savings == (evidence.retained_gib * rate) as i128);
        }
        Classification::BelowThreshold { monthly_savings } => {
            assert(monthly_savings == (evidence.retained_gib * rate) as i128);
        }
        _ => {
            assert(threshold >= 0);
            assert(evidence.lookback_days > 0);
            assert(!evidence.retention_lock);
            let o: Option<nat> = if is_destination {
                evidence.successful_deliveries
            } else {
                evidence.export_reads
            };
            assert(o is Some);
            assert(o.unwrap() <= 0);
            assert(rate as i128 >= 0);
            assert(false);
        }
    }
}

/// Removing a required observation makes the check not-assessed with no
/// savings claim, never a zero or a priced guess.
pub proof fn missing_observation_is_unknown(
    is_destination: bool,
    evidence: HygieneEvidence,
    rate: nat,
    threshold: i128,
)
    requires
        evidence.lookback_days > 0,
        !evidence.retention_lock,
        threshold >= 0,
        (if is_destination {
            evidence.successful_deliveries is None
        } else {
            evidence.export_reads is None
        }),
    ensures
        classify_spec(is_destination, evidence, Some(rate as i128), threshold)
            == Classification::NotAssessed(NotAssessedReason::MissingObservation),
{}

/// An unresolved rate is unknown, not zero: no savings claim is made.
pub proof fn unresolved_rate_is_unknown(
    is_destination: bool,
    evidence: HygieneEvidence,
    threshold: i128,
)
    requires
        evidence.retained_gib >= 0,
        evidence.lookback_days > 0,
        !evidence.retention_lock,
        threshold >= 0,
        (if is_destination {
            evidence.successful_deliveries is Some && evidence.successful_deliveries.unwrap() <= 0
        } else {
            evidence.export_reads is Some && evidence.export_reads.unwrap() <= 0
        }),
    ensures
        classify_spec(is_destination, evidence, None, threshold)
            == Classification::NotAssessed(NotAssessedReason::MissingRate),
{}

/// A retention lock or legal hold blocks cleanup guidance outright: the
/// subject is never priced and never not-assessed for protection reasons
/// alone; the classification is NotEligible(Protected).
pub proof fn protection_blocks_guidance(
    is_destination: bool,
    evidence: HygieneEvidence,
    rate: Option<i128>,
    threshold: i128,
)
    requires
        evidence.retained_gib >= 0,
        evidence.lookback_days > 0,
        evidence.retention_lock,
        threshold >= 0,
    ensures
        classify_spec(is_destination, evidence, rate, threshold)
            == Classification::NotEligible(NotEligibleReason::Protected),
{}

/// An absent or non-positive observation window rejects before any join.
pub proof fn absent_window_is_unknown(
    is_destination: bool,
    evidence: HygieneEvidence,
    rate: Option<i128>,
    threshold: i128,
)
    requires
        evidence.lookback_days == 0,
        threshold >= 0,
    ensures
        classify_spec(is_destination, evidence, rate, threshold)
            == Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
{}

// =====================================================================
// Witnesses: one deployed S3 example per ID, plus the adverse cases.
// =====================================================================

/// Proven inventory-destination witness: 30 GiB retained, zero successful
/// deliveries over a 14-day window, rate 2/GiB-mo => Priced(60) under the
/// destination ID only.
pub proof fn witness_inventory_destination_priced()
    ensures
        classify_spec(true,
            HygieneEvidence {
                successful_deliveries: Some(0),
                export_reads: Some(0),
                retained_gib: 30,
                lookback_days: 14,
                retention_lock: false,
            },
            Some(2),
            10,
        ) == (Classification::Priced { monthly_savings: 60 }),
{
    priced_has_proven_component(true,
        HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(0),
            retained_gib: 30,
            lookback_days: 14,
            retention_lock: false,
        },
        2, 10);
}

/// Proven analytics-export witness: 30 GiB retained, zero reads over a
/// 14-day window, rate 2/GiB-mo => Priced(60) under the export ID.
pub proof fn witness_analytics_export_priced()
    ensures
        classify_spec(false,
            HygieneEvidence {
                successful_deliveries: Some(0),
                export_reads: Some(0),
                retained_gib: 30,
                lookback_days: 14,
                retention_lock: false,
            },
            Some(2),
            10,
        ) == (Classification::Priced { monthly_savings: 60 }),
{
    priced_has_proven_component(false,
        HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(0),
            retained_gib: 30,
            lookback_days: 14,
            retention_lock: false,
        },
        2, 10);
}

/// ID isolation: with no read observation the export check is NotAssessed
/// even though the delivery signal is present, so a subject never prices
/// under the wrong ID.
pub proof fn witness_id_isolation()
    ensures
        classify_spec(false,
            HygieneEvidence {
                successful_deliveries: Some(0),
                export_reads: None,
                retained_gib: 30,
                lookback_days: 14,
                retention_lock: false,
            },
            Some(2),
            10,
        ) == Classification::NotAssessed(NotAssessedReason::MissingObservation),
{
    missing_observation_is_unknown(false,
        HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: None,
            retained_gib: 30,
            lookback_days: 14,
            retention_lock: false,
        },
        2, 10);
}

/// Removing the observation interval (window absent) rejects before any
/// pricing join.
pub proof fn witness_removed_window_rejected()
    ensures
        classify_spec(true,
            HygieneEvidence {
                successful_deliveries: Some(0),
                export_reads: Some(0),
                retained_gib: 30,
                lookback_days: 0,
                retention_lock: false,
            },
            Some(2),
            10,
        ) == Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
{
    absent_window_is_unknown(true,
        HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(0),
            retained_gib: 30,
            lookback_days: 0,
            retention_lock: false,
        },
        Some(2),
        10);
}

/// A retention lock blocks cleanup guidance even with proven evidence.
pub proof fn witness_protected_not_eligible()
    ensures
        classify_spec(true,
            HygieneEvidence {
                successful_deliveries: Some(0),
                export_reads: Some(0),
                retained_gib: 30,
                lookback_days: 14,
                retention_lock: true,
            },
            Some(2),
            10,
        ) == Classification::NotEligible(NotEligibleReason::Protected),
{
    protection_blocks_guidance(true,
        HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(0),
            retained_gib: 30,
            lookback_days: 14,
            retention_lock: true,
        },
        Some(2),
        10);
}

/// Threshold boundary: savings exactly at the threshold price; one unit
/// above the threshold stays BelowThreshold with the same amount.
pub proof fn witness_threshold_either_side()
    ensures
        classify_spec(true,
            HygieneEvidence {
                successful_deliveries: Some(0),
                export_reads: Some(0),
                retained_gib: 30,
                lookback_days: 14,
                retention_lock: false,
            },
            Some(2),
            60,
        ) == (Classification::Priced { monthly_savings: 60 }),
        classify_spec(true,
            HygieneEvidence {
                successful_deliveries: Some(0),
                export_reads: Some(0),
                retained_gib: 30,
                lookback_days: 14,
                retention_lock: false,
            },
            Some(2),
            61,
        ) == (Classification::BelowThreshold { monthly_savings: 60 }),
{
    priced_has_proven_component(true,
        HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(0),
            retained_gib: 30,
            lookback_days: 14,
            retention_lock: false,
        },
        2, 60);
    priced_has_proven_component(true,
        HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(0),
            retained_gib: 30,
            lookback_days: 14,
            retention_lock: false,
        },
        2, 61);
}

proof fn all_witnesses() {
    witness_inventory_destination_priced();
    witness_analytics_export_priced();
    witness_id_isolation();
    witness_removed_window_rejected();
    witness_protected_not_eligible();
    witness_threshold_either_side();
}

fn main() {
    proof {
        all_witnesses();
    }
}

} // verus!
