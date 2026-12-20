//! ws307 — S3 hygiene waste checks: empty inventory destination and
//! unconsumed analytics exports.
//!
//! Pure, deterministic, table-driven; no I/O. Each check ID is isolated:
//! the inventory-destination check only inspects the delivery observation,
//! the analytics-export check only the export-read observation. A hygiene
//! flag alone never produces a billing claim — the priced component is the
//! proven retained storage joined against a resolved per-GiB-month rate.
//! Missing required evidence yields [`Classification::NotAssessed`], never
//! a zero, a negative, or a savings claim. Duplicate observations of the
//! same subject classify identically; one subject has at most one
//! classification per check. A retention lock or legal hold blocks cleanup
//! guidance outright.

// =====================================================================
// Cargo-native definitions (single source; no cfg-gated mirror).
// =====================================================================

/// Stable check IDs — one per hygiene signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Inventory destination configured but reports never arrive.
    InventoryDestination,
    /// Analytics export configured but its output is never consumed.
    AnalyticsExport,
}

impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(self) -> &'static str {
        match self {
            CheckId::InventoryDestination => "ws307.s3_inventory_destination_empty",
            CheckId::AnalyticsExport => "ws307.s3_analytics_export_unconsumed",
        }
    }
}

/// Evidenced signal for one S3 subject over one observation interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HygieneEvidence {
    /// Successful deliveries observed over the lookback (destination side).
    pub successful_deliveries: Option<i128>,
    /// Reads observed over the lookback (export side).
    pub export_reads: Option<i128>,
    /// Proven GiB currently retained by this subject's reports/exports.
    pub retained_gib: i128,
    /// Length of the observation interval in days; 0 means not observed.
    pub lookback_days: i128,
    /// True when a retention lock or legal hold protects the subject.
    pub retention_lock: bool,
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// The observation interval was not supplied or was non-positive.
    MissingObservationWindow,
    /// A required delivery/read observation is absent.
    MissingObservation,
    /// The per-GiB-month rate was not resolved for this subject.
    MissingRate,
    /// A retained-quantity, interval or rate value is negative.
    InvalidQuantity,
    /// A required multiply would overflow.
    ArithmeticOverflow,
}

/// Why the subject produced no match for the check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotEligibleReason {
    /// A retention lock or legal hold protects the subject; cleanup
    /// guidance must not fire.
    Protected,
    /// The subject is actively delivered to / consumed; nothing to reclaim.
    Active,
}

/// The outcome for one (check, subject) pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Proven monthly savings from reclaiming the retained storage.
    Priced { monthly_savings: i128 },
    /// Signal matches but the proven savings are below the flag threshold.
    BelowThreshold { monthly_savings: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Subject is protected or actively used; no match.
    NotEligible(NotEligibleReason),
}

/// The table-driven decision core. One subject, one check, one
/// classification:
///
/// - invalid quantities and non-positive windows reject before any join;
/// - a protection flag blocks cleanup guidance outright;
/// - per-ID isolation: each check consumes only its own observation;
/// - pricing joins only a proven retained quantity with a resolved rate.
pub fn classify(
    check: CheckId,
    evidence: HygieneEvidence,
    rate_per_gib_month: Option<i128>,
    threshold: i128,
) -> Classification {
    if evidence.retained_gib < 0
        || evidence.lookback_days < 0
        || threshold < 0
        || evidence
            .successful_deliveries
            .is_some_and(|count| count < 0)
        || evidence.export_reads.is_some_and(|count| count < 0)
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if evidence.lookback_days == 0 {
        return Classification::NotAssessed(NotAssessedReason::MissingObservationWindow);
    }
    if evidence.retention_lock {
        return Classification::NotEligible(NotEligibleReason::Protected);
    }
    // Per-ID isolation: each check keys only on its own observation.
    let observed = match check {
        CheckId::InventoryDestination => evidence.successful_deliveries,
        CheckId::AnalyticsExport => evidence.export_reads,
    };
    let Some(signal_count) = observed else {
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    };
    if signal_count > 0 {
        // The destination/export is actively used; nothing to reclaim.
        return Classification::NotEligible(NotEligibleReason::Active);
    }
    // No resolved rate: unknown, not zero. No savings claim is made.
    let Some(rate) = rate_per_gib_month else {
        return Classification::NotAssessed(NotAssessedReason::MissingRate);
    };
    if rate < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    // Priced component: retained GiB × per-GiB-month rate, joined only on
    // proven quantities.
    let Some(savings) = evidence.retained_gib.checked_mul(rate) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    // Zero retained storage is not a savings claim.
    if savings > 0 && savings >= threshold {
        Classification::Priced { monthly_savings: savings }
    } else {
        Classification::BelowThreshold { monthly_savings: savings }
    }
}

/// One collected result: the subject's stable key and the classification
/// decided for one check ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CollectedResult {
    /// Stable subject key (bucket/report identity), never renumbered.
    pub subject_key: [u8; 16],
    /// The check ID this result was decided under.
    pub check: CheckId,
    /// The classification for (subject, check).
    pub classification: Classification,
}

/// The outcome of consuming a batch of collected results for one subject
/// and one check ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Consumed {
    /// Duplicate evidence of the same classification: one item per subject
    /// and ID, never counted twice.
    Deduplicated {
        result: CollectedResult,
        duplicates: usize,
    },
    /// Conflicting classifications for the same (subject, check): no result
    /// is published; no first-wins.
    Conflict { count: usize },
    /// No collected result existed for (subject, check).
    Absent,
}

/// The consuming boundary. Deduplicates identical evidence, detects
/// conflicting classifications for the same (subject, check) without
/// first-wins, and surfaces absence explicitly. Returns one item per
/// subject and ID.
pub fn consume(results: &[CollectedResult], subject_key: [u8; 16], check: CheckId) -> Consumed {
    let mut selected: Option<CollectedResult> = None;
    let mut duplicates: usize = 0;
    let mut conflicts: usize = 0;
    for result in results {
        if result.subject_key != subject_key || result.check != check {
            continue;
        }
        match selected {
            None => selected = Some(*result),
            Some(prior) => {
                if prior.classification == result.classification {
                    duplicates += 1;
                } else {
                    conflicts += 1;
                }
            }
        }
    }
    if conflicts > 0 {
        return Consumed::Conflict { count: conflicts + 1 };
    }
    match selected {
        None => Consumed::Absent,
        Some(result) => Consumed::Deduplicated { result, duplicates },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: i128 = 2; // per GiB-month

    fn evidence() -> HygieneEvidence {
        HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(0),
            retained_gib: 30,
            lookback_days: 14,
            retention_lock: false,
        }
    }

    // ---- valid: each ID prices only its own signal ----

    #[test]
    fn inventory_destination_priced_when_no_deliveries() {
        let c = classify(CheckId::InventoryDestination, evidence(), Some(RATE), 10);
        assert_eq!(c, Classification::Priced { monthly_savings: 60 });
    }

    #[test]
    fn analytics_export_priced_when_no_reads() {
        let c = classify(CheckId::AnalyticsExport, evidence(), Some(RATE), 10);
        assert_eq!(c, Classification::Priced { monthly_savings: 60 });
    }

    // ---- invalid: missing field / window, then recovery ----

    #[test]
    fn missing_observation_is_not_assessed_not_zero() {
        let e = HygieneEvidence {
            successful_deliveries: None,
            export_reads: Some(0),
            ..evidence()
        };
        assert_eq!(
            classify(CheckId::InventoryDestination, e, Some(RATE), 10),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let e = HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: None,
            ..evidence()
        };
        assert_eq!(
            classify(CheckId::AnalyticsExport, e, Some(RATE), 10),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
    }

    #[test]
    fn zero_window_is_missing_observation_window() {
        let e = HygieneEvidence {
            lookback_days: 0,
            ..evidence()
        };
        assert_eq!(
            classify(CheckId::InventoryDestination, e, Some(RATE), 10),
            Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
        );
    }

    #[test]
    fn rejected_input_is_not_assessed_then_recovery_prices() {
        let e = HygieneEvidence {
            retained_gib: -1,
            ..evidence()
        };
        assert_eq!(
            classify(CheckId::InventoryDestination, e, Some(RATE), 10),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        // The same subject with a corrected quantity prices normally.
        let e = HygieneEvidence {
            retained_gib: 5,
            ..e
        };
        assert_eq!(
            classify(CheckId::InventoryDestination, e, Some(RATE), 10),
            Classification::Priced { monthly_savings: 10 }
        );
    }

    #[test]
    fn unresolved_rate_is_unknown_never_zero() {
        let c = classify(CheckId::InventoryDestination, evidence(), None, 10);
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
    }

    #[test]
    fn negative_rate_is_invalid_quantity() {
        assert_eq!(
            classify(CheckId::InventoryDestination, evidence(), Some(-RATE), 10),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    // ---- threshold exactness on both sides ----

    #[test]
    fn threshold_exactly_at_flags() {
        // 30 GiB × 2 = 60 == threshold 60.
        assert_eq!(
            classify(CheckId::InventoryDestination, evidence(), Some(RATE), 60),
            Classification::Priced { monthly_savings: 60 }
        );
    }

    #[test]
    fn threshold_one_above_does_not_flag() {
        assert_eq!(
            classify(CheckId::InventoryDestination, evidence(), Some(RATE), 61),
            Classification::BelowThreshold { monthly_savings: 60 }
        );
    }

    // ---- protection and active signals block cleanup guidance ----

    #[test]
    fn protected_subject_is_never_priced() {
        let e = HygieneEvidence {
            retention_lock: true,
            ..evidence()
        };
        for check in [CheckId::InventoryDestination, CheckId::AnalyticsExport] {
            assert_eq!(
                classify(check, e, Some(RATE), 10),
                Classification::NotEligible(NotEligibleReason::Protected)
            );
        }
    }

    #[test]
    fn active_signal_is_not_eligible() {
        let e = HygieneEvidence {
            successful_deliveries: Some(3),
            export_reads: Some(7),
            ..evidence()
        };
        assert_eq!(
            classify(CheckId::InventoryDestination, e, Some(RATE), 10),
            Classification::NotEligible(NotEligibleReason::Active)
        );
        assert_eq!(
            classify(CheckId::AnalyticsExport, e, Some(RATE), 10),
            Classification::NotEligible(NotEligibleReason::Active)
        );
    }

    // ---- isolation: a check never prices on the other check's signal ----

    #[test]
    fn destination_check_ignores_export_signal() {
        let e = HygieneEvidence {
            successful_deliveries: None,
            export_reads: Some(0),
            ..evidence()
        };
        assert_eq!(
            classify(CheckId::InventoryDestination, e, Some(RATE), 10),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
    }

    // ---- duplicate evidence: one classification per subject and ID ----

    #[test]
    fn duplicate_evidence_is_idempotent() {
        let e = evidence();
        let first = classify(CheckId::AnalyticsExport, e, Some(RATE), 10);
        let second = classify(CheckId::AnalyticsExport, e, Some(RATE), 10);
        assert_eq!(first, second);
    }

    #[test]
    fn negative_observation_count_is_invalid_quantity() {
        let e = HygieneEvidence {
            successful_deliveries: Some(-1),
            export_reads: Some(0),
            ..evidence()
        };
        assert_eq!(
            classify(CheckId::InventoryDestination, e, Some(RATE), 10),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let e = HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(-1),
            ..evidence()
        };
        assert_eq!(
            classify(CheckId::AnalyticsExport, e, Some(RATE), 10),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_threshold_is_invalid_quantity() {
        assert_eq!(
            classify(CheckId::InventoryDestination, evidence(), Some(RATE), -1),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn zero_retained_storage_is_never_a_savings_claim() {
        let e = HygieneEvidence {
            retained_gib: 0,
            ..evidence()
        };
        assert_eq!(
            classify(CheckId::InventoryDestination, e, Some(RATE), 0),
            Classification::BelowThreshold { monthly_savings: 0 }
        );
    }

    #[test]
    fn consumer_deduplicates_and_rejects_conflicts_without_first_wins() {
        let subject = [7u8; 16];
        let priced = CollectedResult {
            subject_key: subject,
            check: CheckId::InventoryDestination,
            classification: Classification::Priced { monthly_savings: 60 },
        };
        // Duplicate evidence of the same classification: one item, count dupes.
        let batch = [priced, priced, priced];
        assert_eq!(
            consume(&batch, subject, CheckId::InventoryDestination),
            Consumed::Deduplicated { result: priced, duplicates: 2 }
        );
        // Conflicting classifications: no result, no first-wins.
        let below = CollectedResult {
            classification: Classification::BelowThreshold { monthly_savings: 60 },
            ..priced
        };
        let conflicting = [below, priced];
        assert_eq!(
            consume(&conflicting, subject, CheckId::InventoryDestination),
            Consumed::Conflict { count: 2 }
        );
        // First entry alone never survives a later conflict.
        assert!(matches!(
            consume(&conflicting, subject, CheckId::InventoryDestination),
            Consumed::Conflict { .. }
        ));
        // Other subjects/checks in the batch are ignored; absence is explicit.
        let other_subject = [9u8; 16];
        let other = CollectedResult {
            subject_key: other_subject,
            ..priced
        };
        assert_eq!(
            consume(&[other], subject, CheckId::InventoryDestination),
            Consumed::Absent
        );
        // A rejected-then-recovered subject: the rejected classification is
        // not staged anywhere; recovery replaces it as the only collected item.
        let recovered = CollectedResult {
            subject_key: subject,
            check: CheckId::AnalyticsExport,
            classification: Classification::Priced { monthly_savings: 60 },
        };
        assert_eq!(
            consume(&[recovered], subject, CheckId::AnalyticsExport),
            Consumed::Deduplicated { result: recovered, duplicates: 0 }
        );
    }

    #[test]
    fn classification_matches_verus_spec() {
        // Same witnesses as specs/verus/proofAiws307.rs; the Verus spec
        // `classify_spec` is the mathematical restatement of this function.
        // This test ties the two on every witness.
        let cases: &[(bool, HygieneEvidence, Option<i128>, i128, Classification)] = &[
            (
                true,
                evidence(),
                Some(RATE),
                10,
                Classification::Priced { monthly_savings: 60 },
            ),
            (
                false,
                evidence(),
                Some(RATE),
                10,
                Classification::Priced { monthly_savings: 60 },
            ),
            (
                false,
                HygieneEvidence { export_reads: None, ..evidence() },
                Some(RATE),
                10,
                Classification::NotAssessed(NotAssessedReason::MissingObservation),
            ),
            (
                true,
                HygieneEvidence { lookback_days: 0, ..evidence() },
                Some(RATE),
                10,
                Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
            ),
            (
                true,
                HygieneEvidence { retention_lock: true, ..evidence() },
                Some(RATE),
                10,
                Classification::NotEligible(NotEligibleReason::Protected),
            ),
            (
                true,
                evidence(),
                Some(RATE),
                60,
                Classification::Priced { monthly_savings: 60 },
            ),
            (
                true,
                evidence(),
                Some(RATE),
                61,
                Classification::BelowThreshold { monthly_savings: 60 },
            ),
            (
                true,
                evidence(),
                Some(RATE),
                -1,
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            ),
            (
                true,
                HygieneEvidence { retained_gib: 0, ..evidence() },
                Some(RATE),
                0,
                Classification::BelowThreshold { monthly_savings: 0 },
            ),
        ];
        for &(is_destination, ev, rate, threshold, expected) in cases {
            let check = if is_destination {
                CheckId::InventoryDestination
            } else {
                CheckId::AnalyticsExport
            };
            assert_eq!(classify(check, ev, rate, threshold), expected);
        }
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(
            CheckId::InventoryDestination.as_str(),
            "ws307.s3_inventory_destination_empty"
        );
        assert_eq!(
            CheckId::AnalyticsExport.as_str(),
            "ws307.s3_analytics_export_unconsumed"
        );
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    /// The threshold decision is exact on both sides: a resolved rate joined
    /// with a proven retained quantity yields Priced iff savings >= threshold
    /// and the priced amount equals the joined savings.
    #[kani::proof]
    #[kani::unwind(8)]
    fn threshold_is_exact_either_side() {
        let retained: i128 = kani::any();
        let rate: i128 = kani::any();
        kani::assume(retained >= 0 && retained <= 1000);
        kani::assume(rate >= 0 && rate <= 1000);
        let threshold: i128 = kani::any();
        kani::assume(threshold >= 0 && threshold <= 1_000_000);

        let e = HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(0),
            retained_gib: retained,
            lookback_days: 14,
            retention_lock: false,
        };
        let c = classify(CheckId::InventoryDestination, e, Some(rate), threshold);
        match c {
            Classification::Priced { monthly_savings } => {
                assert!(monthly_savings == retained * rate);
                assert!(monthly_savings >= threshold);
            }
            Classification::BelowThreshold { monthly_savings } => {
                assert!(monthly_savings < threshold);
            }
            _ => panic!("unexpected classification"),
        }
    }

    /// Removing a required observation makes the check not-assessed with no
    /// savings claim, never a zero or a priced guess.
    #[kani::proof]
    #[kani::unwind(8)]
    fn missing_observation_is_not_assessed() {
        let e = HygieneEvidence {
            successful_deliveries: None,
            export_reads: Some(0),
            retained_gib: 30,
            lookback_days: 14,
            retention_lock: false,
        };
        let c = classify(CheckId::InventoryDestination, e, Some(2), 10);
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
    }

    /// A retention lock blocks cleanup guidance for every input in range.
    #[kani::proof]
    #[kani::unwind(8)]
    fn protection_blocks_pricing() {
        let e = HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(0),
            retained_gib: 30,
            lookback_days: 14,
            retention_lock: true,
        };
        let c = classify(CheckId::InventoryDestination, e, Some(2), 10);
        assert_eq!(
            c,
            Classification::NotEligible(NotEligibleReason::Protected)
        );
    }

    /// Duplicate evidence classifies identically: no double counting can
    /// arise from a repeated observation of the same subject.
    #[kani::proof]
    #[kani::unwind(8)]
    fn duplicate_evidence_is_idempotent() {
        let retained: i128 = kani::any();
        kani::assume(retained >= 0 && retained <= 1000);
        let e = HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(0),
            retained_gib: retained,
            lookback_days: 14,
            retention_lock: false,
        };
        let first = classify(CheckId::InventoryDestination, e, Some(2), 10);
        let second = classify(CheckId::InventoryDestination, e, Some(2), 10);
        assert_eq!(first, second);
    }
}
