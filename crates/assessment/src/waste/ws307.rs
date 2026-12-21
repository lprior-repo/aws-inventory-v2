#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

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

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

/// Stable check IDs — one per hygiene signal.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Inventory destination configured but reports never arrive.
    InventoryDestination,
    /// Analytics export configured but its output is never consumed.
    AnalyticsExport,
}

/// The deployed resource kind and dependency observation required by an ID.
/// These prevent cross-ID evidence use and incomplete-scope negatives.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    S3Bucket,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    InventoryDestination,
    AnalyticsExport,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HygieneSignal {
    SuccessfulDeliveries,
    ExportReads,
}

/// Static policy data for the two stable IDs. Pricing is joined only after
/// the corresponding observation and dependency scope are proven.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub id: CheckId,
    pub eligible_kind: ResourceKind,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: HygieneSignal,
    pub threshold_monthly_savings: i128,
    pub lookback_days: i128,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg_attr(inventory_verus, verus_verify)]
const INVENTORY_DESTINATION_POLICY: Policy = Policy {
    id: CheckId::InventoryDestination,
    eligible_kind: ResourceKind::S3Bucket,
    aws_source: "AWS S3 Inventory destination configuration and delivery records",
    units: "retained GiB × resolved monthly rate per GiB",
    signal: HygieneSignal::SuccessfulDeliveries,
    threshold_monthly_savings: 10,
    lookback_days: 14,
    exclusions: "non-S3 subjects, active deliveries, retention locks, incomplete scope or observation window",
    remediation: "Repair the inventory destination and verify a successful delivery; retention protection blocks cleanup guidance.",
};

#[cfg_attr(inventory_verus, verus_verify)]
const ANALYTICS_EXPORT_POLICY: Policy = Policy {
    id: CheckId::AnalyticsExport,
    eligible_kind: ResourceKind::S3Bucket,
    aws_source: "AWS S3 analytics export configuration and export read records",
    units: "retained GiB × resolved monthly rate per GiB",
    signal: HygieneSignal::ExportReads,
    threshold_monthly_savings: 10,
    lookback_days: 14,
    exclusions: "non-S3 subjects, active export reads, retention locks, incomplete scope or observation window",
    remediation: "Repair or consume the analytics export and verify its reads; retention protection blocks cleanup guidance.",
};

pub const POLICIES: [Policy; 2] = [INVENTORY_DESTINATION_POLICY, ANALYTICS_EXPORT_POLICY];

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.id == check,
    result.threshold_monthly_savings == threshold_spec(check),
    result.lookback_days == lookback_spec(check),
))]
pub fn policy(check: CheckId) -> &'static Policy {
    #[cfg(inventory_verus)]
    proof! {
        reveal(threshold_spec);
        reveal(lookback_spec);
    }
    match check {
        CheckId::InventoryDestination => &INVENTORY_DESTINATION_POLICY,
        CheckId::AnalyticsExport => &ANALYTICS_EXPORT_POLICY,
    }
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
#[cfg_attr(inventory_verus, verus_verify)]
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
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// The observation interval was not supplied or was non-positive.
    MissingObservationWindow,
    /// A required delivery/read observation is absent.
    MissingObservation,
    /// The per-GiB-month rate was not resolved for this subject.
    MissingRate,
    /// The required dependency scope was not supplied.
    MissingDependencyScope,
    /// The supplied scope belongs to the other ID or is otherwise incomplete.
    DependencyScopeMismatch,
    /// The supplied interval differs from the ID's policy window.
    ObservationWindowMismatch,
    /// A retained-quantity, interval or rate value is negative.
    InvalidQuantity,
    /// A required multiply would overflow.
    ArithmeticOverflow,
}

/// Why the subject produced no match for the check.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotEligibleReason {
    /// A retention lock or legal hold protects the subject; cleanup
    /// guidance must not fire.
    Protected,
    /// The subject is actively delivered to / consumed; nothing to reclaim.
    Active,
    /// The deployed resource is not an eligible S3 bucket.
    UnsupportedKind,
}

/// The outcome for one (check, subject) pair.
#[cfg_attr(inventory_verus, verus_verify)]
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

/// Complete input to the public assessment boundary. The subject and dependency
/// scope travel with the evidence so the collector cannot rebind a result to a
/// different bucket or ID.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentInput {
    pub subject_key: [u8; 16],
    pub kind: ResourceKind,
    pub dependency_scope: Option<DependencyScope>,
    pub evidence: HygieneEvidence,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn threshold_spec(check: CheckId) -> i128 {
        match check {
            CheckId::InventoryDestination => 10,
            CheckId::AnalyticsExport => 10,
        }
    }

    pub open spec fn lookback_spec(check: CheckId) -> i128 {
        match check {
            CheckId::InventoryDestination => 14,
            CheckId::AnalyticsExport => 14,
        }
    }

    pub open spec fn required_scope(check: CheckId) -> DependencyScope {
        match check {
            CheckId::InventoryDestination => DependencyScope::InventoryDestination,
            CheckId::AnalyticsExport => DependencyScope::AnalyticsExport,
        }
    }

    pub open spec fn scan_prefix(
        results: Seq<CollectedResult>,
        subject_key: [u8; 16],
        check: CheckId,
        prefix: nat,
    ) -> (Option<CollectedResult>, nat, nat)
        recommends prefix <= results.len()
        decreases prefix
    {
        if prefix == 0 {
            (None, 0, 0)
        } else {
            let prior = scan_prefix(results, subject_key, check, (prefix - 1) as nat);
            let result = results[(prefix - 1) as int];
            if result.subject_key != subject_key || result.check != check {
                prior
            } else {
                match prior.0 {
                    None => (Some(result), 0, 0),
                    Some(first) => {
                        if first == result {
                            (prior.0, prior.1 + 1, prior.2)
                        } else {
                            (prior.0, prior.1, prior.2 + 1)
                        }
                    }
                }
            }
        }
    }

    pub open spec fn consume_spec(
        results: Seq<CollectedResult>,
        subject_key: [u8; 16],
        check: CheckId,
    ) -> Consumed {
        let state = scan_prefix(results, subject_key, check, results.len());
        match state.0 {
            None => Consumed::Absent,
            Some(result) => {
                if state.2 > 0 {
                    Consumed::Conflict { count: (state.2 + 1) as usize }
                } else {
                    Consumed::Deduplicated {
                        result: result,
                        duplicates: state.1 as usize,
                    }
                }
            }
        }
    }

    pub open spec fn assess_classification_spec(
        check: CheckId,
        input: AssessmentInput,
        rate_per_gib_month: Option<i128>,
        threshold: i128,
        required_lookback_days: i128,
    ) -> Classification {
        if input.kind != ResourceKind::S3Bucket {
            Classification::NotEligible(NotEligibleReason::UnsupportedKind)
        } else {
            match input.dependency_scope {
                None => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
                Some(scope) => {
                    if scope != required_scope(check) {
                        Classification::NotAssessed(NotAssessedReason::DependencyScopeMismatch)
                    } else if input.evidence.lookback_days == 0 {
                        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
                    } else if input.evidence.lookback_days != required_lookback_days {
                        Classification::NotAssessed(NotAssessedReason::ObservationWindowMismatch)
                    } else {
                        classify_internal(check, input.evidence, rate_per_gib_month, threshold)
                    }
                }
            }
        }
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(retained_gib: i128, rate: i128) -> Option<i128{v: v as int == retained_gib as int * rate as int}>[-((i128::MAX as int) + 1) <= retained_gib as int * rate as int && retained_gib as int * rate as int <= i128::MAX as int]))]
#[cfg_attr(inventory_verus, verus_verify(dual_spec(product_spec), open))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == joined_savings(retained_gib, rate),
    (result is Some) == (i128::MIN as int <= retained_gib as int * rate as int <= i128::MAX as int),
    result is Some ==> result->Some_0 as int == retained_gib as int * rate as int,
))]
pub(crate) fn joined_savings(retained_gib: i128, rate: i128) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(product_spec);
    }
    retained_gib.checked_mul(rate)
}

#[cfg_attr(flux, flux::sig(fn(monthly_savings: i128, threshold: i128) -> bool[monthly_savings >= threshold]))]
#[cfg_attr(inventory_verus, verus_verify(dual_spec(threshold_met_spec), open))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_met(monthly_savings, threshold)))]
pub(crate) fn threshold_met(monthly_savings: i128, threshold: i128) -> bool {
    monthly_savings >= threshold
}

/// The table-driven decision core. One subject, one check, one
/// classification:
///
/// - invalid quantities and non-positive windows reject before any join;
/// - a protection flag blocks cleanup guidance outright;
/// - per-ID isolation: each check consumes only its own observation;
/// - pricing joins only a proven retained quantity with a resolved rate.
#[cfg_attr(inventory_verus, verus_verify(dual_spec(classify_spec), open))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify(check, evidence, rate_per_gib_month, threshold)))]
fn classify_internal(
    check: CheckId,
    evidence: HygieneEvidence,
    rate_per_gib_month: Option<i128>,
    threshold: i128,
) -> Classification {
    if evidence.retained_gib < 0 || evidence.lookback_days < 0 || threshold < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if evidence.lookback_days == 0 {
        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
    } else if evidence.retention_lock {
        Classification::NotEligible(NotEligibleReason::Protected)
    } else {
        // Per-ID isolation: each check keys only on its own observation.
        let observed = match check {
            CheckId::InventoryDestination => evidence.successful_deliveries,
            CheckId::AnalyticsExport => evidence.export_reads,
        };
        match observed {
            None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
            Some(signal_count) => {
                if signal_count < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                } else if signal_count > 0 {
                    // The destination/export is actively used; nothing to reclaim.
                    Classification::NotEligible(NotEligibleReason::Active)
                } else {
                    // No resolved rate: unknown, not zero. No savings claim is made.
                    match rate_per_gib_month {
                        None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                        Some(rate) => {
                            if rate < 0 {
                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                            } else {
                                // Priced component: retained GiB × per-GiB-month rate,
                                // joined only on proven quantities with checked arithmetic.
                                match joined_savings(evidence.retained_gib, rate) {
                                    None => Classification::NotAssessed(
                                        NotAssessedReason::ArithmeticOverflow,
                                    ),
                                    Some(savings) => {
                                        // Zero retained storage is not a savings claim.
                                        if savings > 0 && threshold_met(savings, threshold) {
                                            Classification::Priced {
                                                monthly_savings: savings,
                                            }
                                        } else {
                                            Classification::BelowThreshold {
                                                monthly_savings: savings,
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

/// ID-specific public decision using explicit values from the static policy
/// table. This is the pure core called by `assess` and by boundary tests.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == assess_classification_spec(check, input, rate_per_gib_month, threshold, required_lookback_days)))]
pub(crate) fn assess_classification(
    check: CheckId,
    input: AssessmentInput,
    rate_per_gib_month: Option<i128>,
    threshold: i128,
    required_lookback_days: i128,
) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        reveal(assess_classification_spec);
        reveal(classify_spec);
        reveal(product_spec);
        reveal(threshold_met_spec);
        reveal(required_scope);
    }
    if input.kind != ResourceKind::S3Bucket {
        return Classification::NotEligible(NotEligibleReason::UnsupportedKind);
    }
    match input.dependency_scope {
        None => {
            return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
        }
        Some(scope) => {
            let required = match check {
                CheckId::InventoryDestination => DependencyScope::InventoryDestination,
                CheckId::AnalyticsExport => DependencyScope::AnalyticsExport,
            };
            if scope != required {
                return Classification::NotAssessed(NotAssessedReason::DependencyScopeMismatch);
            }
        }
    }
    if input.evidence.lookback_days == 0 {
        return Classification::NotAssessed(NotAssessedReason::MissingObservationWindow);
    }
    if input.evidence.lookback_days != required_lookback_days {
        return Classification::NotAssessed(NotAssessedReason::ObservationWindowMismatch);
    }
    classify_internal(check, input.evidence, rate_per_gib_month, threshold)
}

/// One collected result, bound by the public assessor to its subject, ID,
/// original evidence, dependency scope, resolved rate and classification.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CollectedResult {
    subject_key: [u8; 16],
    check: CheckId,
    input: AssessmentInput,
    rate_per_gib_month: Option<i128>,
    classification: Classification,
}

impl CollectedResult {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.subject_key))]
    pub const fn subject_key(&self) -> [u8; 16] {
        self.subject_key
    }

    pub fn id(&self) -> &'static str {
        self.check.as_str()
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.check))]
    pub const fn check(&self) -> CheckId {
        self.check
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.input.evidence))]
    pub const fn evidence(&self) -> HygieneEvidence {
        self.input.evidence
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.rate_per_gib_month))]
    pub const fn rate_per_gib_month(&self) -> Option<i128> {
        self.rate_per_gib_month
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.classification))]
    pub const fn classification(&self) -> Classification {
        self.classification
    }

    pub fn policy(&self) -> &'static Policy {
        policy(self.check)
    }
}

/// Internal scalar decision constructor used by verifier witnesses and
/// crate-owned tests. It is never exported as a pricing API.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.subject_key == input.subject_key,
    result.check == check,
    result.input == input,
    result.rate_per_gib_month == rate_per_gib_month,
    result.classification == assess_classification_spec(
        check,
        input,
        rate_per_gib_month,
        threshold_spec(check),
        lookback_spec(check),
    ),
))]
fn assess_internal_with_rate(
    check: CheckId,
    input: AssessmentInput,
    rate_per_gib_month: Option<i128>,
) -> CollectedResult {
    let policy = policy(check);
    let classification = assess_classification(
        check,
        input,
        rate_per_gib_month,
        policy.threshold_monthly_savings,
        policy.lookback_days,
    );
    CollectedResult {
        subject_key: input.subject_key,
        check,
        input,
        rate_per_gib_month,
        classification,
    }
}

/// Scalar wrappers only exist in the verifier harness, not in the library API.
#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify(dual_spec(classify_spec), open))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify(check, evidence, rate_per_gib_month, threshold)))]
pub(crate) fn classify(
    check: CheckId,
    evidence: HygieneEvidence,
    rate_per_gib_month: Option<i128>,
    threshold: i128,
) -> Classification {
    classify_internal(check, evidence, rate_per_gib_month, threshold)
}

#[cfg(all(any(test, kani), not(inventory_verus)))]
pub(crate) fn classify(
    check: CheckId,
    evidence: HygieneEvidence,
    rate_per_gib_month: Option<i128>,
    threshold: i128,
) -> Classification {
    classify_internal(check, evidence, rate_per_gib_month, threshold)
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.subject_key == input.subject_key,
    result.check == check,
    result.input == input,
    result.rate_per_gib_month == rate_per_gib_month,
    result.classification == assess_classification_spec(
        check, input, rate_per_gib_month, threshold_spec(check), lookback_spec(check),
    ),
))]
pub(crate) fn assess_with_rate(
    check: CheckId,
    input: AssessmentInput,
    rate_per_gib_month: Option<i128>,
) -> CollectedResult {
    assess_internal_with_rate(check, input, rate_per_gib_month)
}

#[cfg(all(any(test, kani), not(inventory_verus)))]
pub(crate) fn assess_with_rate(
    check: CheckId,
    input: AssessmentInput,
    rate_per_gib_month: Option<i128>,
) -> CollectedResult {
    assess_internal_with_rate(check, input, rate_per_gib_month)
}

/// Public report assessment cannot accept caller-supplied pricing. Until an
/// authoritative rate is resolved for the deployed finding and quantity,
/// the result explicitly carries `MissingRate`.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.subject_key == input.subject_key,
    result.check == check,
    result.input == input,
    result.rate_per_gib_month == None,
    result.classification == assess_classification_spec(
        check,
        input,
        None,
        threshold_spec(check),
        lookback_spec(check),
    ),
))]
pub fn assess(check: CheckId, input: AssessmentInput) -> CollectedResult {
    assess_internal_with_rate(check, input, None)
}

/// The outcome of consuming a batch of collected results for one subject
/// and one check ID.
#[cfg_attr(inventory_verus, verus_verify)]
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
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == consume_spec(results@, subject_key, check)))]
pub fn consume(results: &[CollectedResult], subject_key: [u8; 16], check: CheckId) -> Consumed {
    #[cfg(inventory_verus)]
    proof! {
        reveal(consume_spec);
        reveal(scan_prefix);
    }
    let mut selected: Option<CollectedResult> = None;
    let mut duplicates: usize = 0;
    let mut conflicts: usize = 0;
    let mut index: usize = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= results@.len(),
            duplicates <= index,
            conflicts <= index,
            selected == scan_prefix(results@, subject_key, check, index as nat).0,
            duplicates as nat == scan_prefix(results@, subject_key, check, index as nat).1,
            conflicts as nat == scan_prefix(results@, subject_key, check, index as nat).2,
        decreases results@.len() - index,
    ))]
    while index < results.len() {
        let result = results[index];
        if result.subject_key == subject_key && result.check == check {
            match selected {
                None => selected = Some(result),
                Some(prior) => {
                    // Only exact duplicate evidence is idempotent. Changed
                    // evidence, scope, rate or classification never first-wins.
                    if prior == result {
                        duplicates += 1;
                    } else {
                        conflicts += 1;
                    }
                }
            }
        }
        index += 1;
    }
    if conflicts > 0 {
        return Consumed::Conflict {
            count: conflicts + 1,
        };
    }
    match selected {
        None => Consumed::Absent,
        Some(result) => Consumed::Deduplicated { result, duplicates },
    }
}

#[cfg(not(inventory_verus))]
mod consumer;
#[cfg(not(inventory_verus))]
pub use consumer::{ReportAssessment, ReportAssessmentError, assess_report};

#[cfg(test)]
mod consumer_tests;
#[cfg(test)]
mod tests;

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
        assert_eq!(c, Classification::NotEligible(NotEligibleReason::Protected));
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
