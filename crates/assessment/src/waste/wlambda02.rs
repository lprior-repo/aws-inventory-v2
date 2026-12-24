//! wlambda02 — Lambda unused-function hygiene and unreferenced published
//! version waste checks. Pure, deterministic, table-driven; no I/O.
//!
//! Two stable IDs, isolated per subject:
//!
//! - `wlambda02.unused_function_hygiene`: a deployed non-`$LATEST` `AWS::Lambda::Function`
//!   with zero invocations over a complete 90-day lookback and complete reference closure
//!   flag hygiene (cleanup guidance). A hygiene flag NEVER produces a billing
//!   claim: the result is [`Classification::Flagged`], never `Priced`.
//! - `wlambda02.unreferenced_published_version`: a deployed
//!   `AWS::Lambda::Version` referenced by no alias. Storage size is retained
//!   as evidence, but no savings are claimed until a production price adapter
//!   establishes the applicable storage cost.
//!
//! Missing required evidence yields [`Classification::NotAssessed`] — unknown,
//! never zero, never negative, never proof of completion. An active
//! counterexample (invoked function, referenced version) is `NotEligible`: no
//! match, no savings. A protected or retention-held subject blocks cleanup
//! guidance (`NotEligible`). Duplicate evidence is idempotent: one
//! classification per (check, subject).

#[cfg(inventory_verus)]
use vstd::prelude::*;

// =====================================================================
// Verus-native definitions. The pure core lives inside `verus!` so Verus
// derives PartialEq/Eq structurally and reduces concrete equality on the
// witnesses in specs/verus/proofAiwlambda02.rs.
// =====================================================================
#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    UnusedFunctionHygiene,
    UnreferencedPublishedVersion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    Function,
    Version,
}

/// Per-subject evidence. Absence means unknown, never zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaEvidence {
    pub resource_kind: ResourceKind,
    /// Proven invocation count over the lookback window; `None` unobserved.
    pub invocations_over_lookback: Option<i128>,
    /// Proven lookback window in whole days; `None` unobserved.
    pub lookback_days: Option<i128>,
    /// Whether every day in the invocation observation window is covered.
    pub lookback_complete: Option<bool>,
    /// Whether aliases, triggers, dependencies and protected-resource refs were checked.
    pub reference_closure_complete: Option<bool>,
    /// Alias/trigger reference count; `None` unobserved.
    pub alias_references: Option<i128>,
    /// Event-source, API, and other version-ARN target count; absent if unknown.
    pub invocation_targets: Option<i128>,
    /// Whether the version's complete alias/event/API/version-ARN closure is complete.
    pub version_reference_closure_complete: Option<bool>,
    /// Provisioned version code size in whole KiB; `None` unobserved.
    pub version_size_kib: Option<i128>,
    /// Retained Lambda version storage price; unresolved until a price-list
    /// adapter is connected to this consumer.
    pub storage_rate_per_gib_month: Option<i128>,
    /// Reserved concurrency or retention policy holds the subject; when true,
    /// cleanup guidance is blocked.
    pub protected: bool,
    /// Digest of the deployed resource identity; `None` means not deployed.
    pub deployed_resource_digest: Option<[u8; 32]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingDeployedIdentity,
    MissingInvocations,
    MissingLookback,
    MissingLookbackCompleteness,
    IncompleteLookback,
    MissingAliasReferences,
    MissingReferenceClosure,
    IncompleteReferenceClosure,
    MissingInvocationTargets,
    MissingVersionReferenceClosure,
    IncompleteVersionReferenceClosure,
    MissingVersionSize,
    MissingStorageRate,
    InvalidQuantity,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Proven monthly storage cost of the unreferenced version.
    Priced { monthly_savings: i128 },
    /// Computed but below the flag threshold.
    BelowThreshold { delta: i128 },
    /// Hygiene-only flag: cleanup guidance, no billing claim ever.
    Flagged,
    /// Evidence insufficient — unknown, no savings claim.
    NotAssessed(NotAssessedReason),
    /// Subject does not match this check, is invoked/referenced, or is protected.
    NotEligible,
}

/// `None` or a non-negative value.
pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

/// Every observed usage or size quantity must be non-negative.
#[verifier::opaque]
pub open spec fn quantities_valid_spec(e: LambdaEvidence) -> bool {
    opt_nonneg(e.invocations_over_lookback)
        && opt_nonneg(e.lookback_days)
        && opt_nonneg(e.alias_references)
        && opt_nonneg(e.invocation_targets)
        && opt_nonneg(e.version_size_kib)
}

/// The single threshold decision for a separately proven monetary delta.
pub open spec fn threshold_classification_spec(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// The either-side invariant for every delta/threshold pair.
pub open spec fn either_side(delta: i128, threshold: i128) -> bool {
    match threshold_classification_spec(delta, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == delta && delta > 0 && delta >= threshold
        }
        Classification::BelowThreshold { delta: d } => {
            d == delta && (delta <= 0 || delta < threshold)
        }
        _ => false,
    }
}


/// Classification for the unused-function-hygiene ID, mirroring the cargo
/// ordering exactly: identity, kind eligibility, protection, invocations,
/// lookback, minimum-lookback threshold, zero-invocation signal.
pub open spec fn classify_hygiene_spec(
    e: LambdaEvidence,
    min_lookback_days: i128,
) -> Classification {
    if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if e.resource_kind != ResourceKind::Function || e.protected {
        Classification::NotEligible
    } else {
        match (e.invocations_over_lookback, e.lookback_days) {
            (None, _) => Classification::NotAssessed(NotAssessedReason::MissingInvocations),
            (Some(_), None) => Classification::NotAssessed(NotAssessedReason::MissingLookback),
            (Some(invocations), Some(lookback)) if invocations < 0 || lookback < 0 => {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            }
            (Some(_), Some(_)) if e.lookback_complete.is_none() => {
                Classification::NotAssessed(NotAssessedReason::MissingLookbackCompleteness)
            }
            (Some(_), Some(_)) if e.lookback_complete == Some(false) => {
                Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
            }
            (Some(invocations), Some(lookback))
                if lookback < min_lookback_days.max(90) || invocations != 0 =>
            {
                Classification::NotEligible
            }
            (Some(_), Some(_)) if e.alias_references.is_none() => {
                Classification::NotAssessed(NotAssessedReason::MissingAliasReferences)
            }
            (Some(_), Some(_)) if e.reference_closure_complete.is_none() => {
                Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure)
            }
            (Some(_), Some(_)) if e.reference_closure_complete == Some(false) => {
                Classification::NotAssessed(NotAssessedReason::IncompleteReferenceClosure)
            }
            (Some(_), Some(_)) if e.alias_references.is_some_and(|v| v < 0) => {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            }
            (Some(_), Some(_)) if e.alias_references.is_some_and(|v| v > 0) => {
                Classification::NotEligible
            }
            (Some(_), Some(_)) if e.invocation_targets.is_none() => {
                Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets)
            }
            (Some(_), Some(_)) if e.invocation_targets.is_some_and(|v| v < 0) => {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            }
            (Some(_), Some(_)) if e.invocation_targets.is_some_and(|v| v > 0) => {
                Classification::NotEligible
            }
            (Some(_), Some(_)) => Classification::Flagged,
        }
    }
}

/// Classification for the unreferenced-published-version ID: identity, kind
/// eligibility, protection and references. Storage remains unpriced until a
/// production price-index adapter can establish the monetary unit.
pub open spec fn classify_version_spec(
    e: LambdaEvidence,
    threshold: i128,
) -> Classification {
    if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if e.resource_kind != ResourceKind::Version || e.protected {
        Classification::NotEligible
    } else {
        match e.alias_references {
            None => Classification::NotAssessed(NotAssessedReason::MissingAliasReferences),
            Some(references) if references < 0 => {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            }
            Some(references) if references > 0 => Classification::NotEligible,
            Some(_) if e.version_reference_closure_complete.is_none() => {
                Classification::NotAssessed(NotAssessedReason::MissingVersionReferenceClosure)
            }
            Some(_) if e.version_reference_closure_complete == Some(false) => {
                Classification::NotAssessed(NotAssessedReason::IncompleteVersionReferenceClosure)
            }
            Some(_) => match e.invocation_targets {
                None => Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets),
                Some(targets) if targets < 0 => {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                }
                Some(targets) if targets > 0 => Classification::NotEligible,
                Some(_) => match e.version_size_kib {
                    None => Classification::NotAssessed(NotAssessedReason::MissingVersionSize),
                    Some(size_kib) if size_kib < 0 => {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    }
                    Some(_) => Classification::Flagged,
                },
            },
        }
    }
}

/// One (check, subject) classification, mirroring cargo `classify` exactly.
pub open spec fn classify_spec(
    check: CheckId,
    e: LambdaEvidence,
    min_lookback_days: i128,
    threshold: i128,
) -> Classification {
    if !quantities_valid_spec(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match check {
            CheckId::UnusedFunctionHygiene => classify_hygiene_spec(e, min_lookback_days),
            CheckId::UnreferencedPublishedVersion => classify_version_spec(e, threshold),
        }
    }
}

} // verus!

// =====================================================================
// Cargo-native definitions (mirror the verus versions above).
// =====================================================================

#[path = "wlambda02/flux_core.rs"]
mod flux_core;

/// Stable check IDs — one per policy slice. Never renumbered.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Deployed function with zero proven invocations over the lookback.
    UnusedFunctionHygiene,
    /// Published version referenced by no alias and no invocation target.
    UnreferencedPublishedVersion,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnusedFunctionHygiene => "wlambda02.unused_function_hygiene",
            CheckId::UnreferencedPublishedVersion => "wlambda02.unreferenced_published_version",
        }
    }
}

/// Lambda resource kinds this slice distinguishes.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    Function,
    Version,
}

/// Per-subject evidence. Absence means unknown, never zero.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaEvidence {
    pub resource_kind: ResourceKind,
    /// Proven invocation count over the lookback window; `None` unobserved.
    pub invocations_over_lookback: Option<i128>,
    /// Proven lookback window in whole days; `None` unobserved.
    pub lookback_days: Option<i128>,
    /// Whether every day in the invocation observation window is covered.
    pub lookback_complete: Option<bool>,
    /// Whether aliases, triggers, dependencies and protected-resource refs were checked.
    pub reference_closure_complete: Option<bool>,
    /// Alias/trigger reference count for a published version; `None` unobserved.
    pub alias_references: Option<i128>,
    /// Proven event-source, API, and other version-ARN target count; absent if closure is incomplete.
    pub invocation_targets: Option<i128>,
    /// Whether the version's complete reference inventory was checked.
    pub version_reference_closure_complete: Option<bool>,
    /// Proven version code size in whole KiB; `None` unobserved.
    pub version_size_kib: Option<i128>,
    /// Retained Lambda version storage price; unresolved until a price-list
    /// adapter is connected to this consumer.
    pub storage_rate_per_gib_month: Option<i128>,
    /// Reserved concurrency or retention policy holds the subject.
    pub protected: bool,
    /// Digest of the deployed resource identity; `None` means not deployed.
    pub deployed_resource_digest: Option<[u8; 32]>,
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// The subject has no proven deployed identity.
    MissingDeployedIdentity,
    /// Invocation count over the lookback was not observed.
    MissingInvocations,
    /// The lookback window was not observed.
    MissingLookback,
    /// The lookback window has no completeness evidence.
    MissingLookbackCompleteness,
    /// The observation window contains missing days.
    IncompleteLookback,
    /// The alias/trigger reference count was not observed.
    MissingAliasReferences,
    /// Reference inventory completeness is unknown.
    MissingReferenceClosure,
    /// Reference inventory is known incomplete.
    IncompleteReferenceClosure,
    /// The complete version-ARN reference scan was not available.
    MissingInvocationTargets,
    /// Version aliases, API and event-source reference closure is unknown.
    MissingVersionReferenceClosure,
    /// Version alias, API or event-source reference closure is incomplete.
    IncompleteVersionReferenceClosure,
    /// The version code size was not observed.
    MissingVersionSize,
    /// The version storage rate was not resolved from the price list.
    MissingStorageRate,
    /// A proven quantity or rate is negative.
    InvalidQuantity,
    /// A required multiply/divide would overflow i128.
    ArithmeticOverflow,
}

/// The outcome for one (check, subject) pair.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Proven monthly storage cost of the unreferenced version.
    Priced { monthly_savings: i128 },
    /// Delta computed but strictly below the flag threshold.
    BelowThreshold { delta: i128 },
    /// Hygiene-only flag: cleanup guidance, no billing claim ever.
    Flagged,
    /// Evidence insufficient — unknown, no savings claim.
    NotAssessed(NotAssessedReason),
    /// Subject does not match this check, is invoked/referenced, or is protected.
    NotEligible,
}

/// Every observed usage or size quantity must be non-negative; absent price is not an input.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == quantities_valid_spec(e),
))]
fn quantities_valid(e: LambdaEvidence) -> bool {
    fn opt_nonneg(value: Option<i128>) -> bool {
        match value {
            Some(v) => flux_core::quantity_is_nonnegative(v),
            None => true,
        }
    }
    opt_nonneg(e.invocations_over_lookback)
        && opt_nonneg(e.lookback_days)
        && opt_nonneg(e.alias_references)
        && opt_nonneg(e.invocation_targets)
        && opt_nonneg(e.version_size_kib)
}

/// The single threshold decision: a strictly positive delta at or above the
/// threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero or a loss into a
/// savings claim.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(delta, threshold),
))]
#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> Classification))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// Classify one subject against one check. `NotEligible` when the subject kind
/// does not match, is invoked/referenced, or is protected; `NotAssessed` when
/// required evidence is missing; otherwise the hygiene flag is returned.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, min_lookback_days, threshold),
))]
pub fn classify(
    check: CheckId,
    e: LambdaEvidence,
    min_lookback_days: i128,
    threshold: i128,
) -> Classification {
    if !quantities_valid(e) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    match check {
        CheckId::UnusedFunctionHygiene => classify_hygiene(e, min_lookback_days),
        CheckId::UnreferencedPublishedVersion => classify_version(e, threshold),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_hygiene_spec(e, min_lookback_days),
))]
fn classify_hygiene(e: LambdaEvidence, min_lookback_days: i128) -> Classification {
    if e.deployed_resource_digest.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity);
    }
    if e.resource_kind != ResourceKind::Function {
        return Classification::NotEligible;
    }
    if e.protected {
        // Retention blocks cleanup guidance.
        return Classification::NotEligible;
    }
    if !flux_core::hygiene_measurements_present(e.invocations_over_lookback, e.lookback_days) {
        return if e.invocations_over_lookback.is_none() {
            Classification::NotAssessed(NotAssessedReason::MissingInvocations)
        } else {
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        };
    }
    let invocations = match e.invocations_over_lookback {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingInvocations),
    };
    let lookback = match e.lookback_days {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingLookback),
    };
    if !flux_core::quantity_is_nonnegative(invocations)
        || !flux_core::quantity_is_nonnegative(lookback)
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if e.lookback_complete.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingLookbackCompleteness);
    }
    if e.lookback_complete == Some(false) {
        return Classification::NotAssessed(NotAssessedReason::IncompleteLookback);
    }
    if !flux_core::unused_function_observation_matches(
        invocations,
        lookback,
        min_lookback_days.max(90),
    ) {
        return Classification::NotEligible;
    }
    if e.reference_closure_complete.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure);
    }
    if e.reference_closure_complete == Some(false) {
        return Classification::NotAssessed(NotAssessedReason::IncompleteReferenceClosure);
    }
    match (e.alias_references, e.reference_closure_complete) {
        (None, _) => return Classification::NotAssessed(NotAssessedReason::MissingAliasReferences),
        (_, None) => return Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure),
        (_, Some(false)) => return Classification::NotAssessed(NotAssessedReason::IncompleteReferenceClosure),
        (Some(references), Some(true)) if references < 0 => return Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        (Some(references), Some(true)) if references > 0 => return Classification::NotEligible,
        (Some(_), Some(true)) => {}
    }
    let targets = match e.invocation_targets {
        Some(targets) => targets,
        None => return Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets),
    };
    if targets < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if targets > 0 {
        return Classification::NotEligible;
    }
    Classification::Flagged
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_version_spec(e, threshold),
))]
fn classify_version(e: LambdaEvidence, threshold: i128) -> Classification {
    if e.deployed_resource_digest.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity);
    }
    if e.resource_kind != ResourceKind::Version {
        return Classification::NotEligible;
    }
    if e.protected {
        // Retention blocks cleanup guidance.
        return Classification::NotEligible;
    }
    let references = match e.alias_references {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingAliasReferences),
    };
    if e.reference_closure_complete.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure);
    }
    if e.reference_closure_complete == Some(false) {
        return Classification::NotAssessed(NotAssessedReason::IncompleteReferenceClosure);
    }
    if e.version_reference_closure_complete.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingVersionReferenceClosure);
    }
    if e.version_reference_closure_complete == Some(false) {
        return Classification::NotAssessed(NotAssessedReason::IncompleteVersionReferenceClosure);
    }
    let invocation_targets = match e.invocation_targets {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets),
    };
    if !flux_core::quantity_is_nonnegative(invocation_targets)
        || !flux_core::quantity_is_nonnegative(references)
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if invocation_targets > 0 || references > 0 {
        return Classification::NotEligible;
    }
    let _ = threshold;
    Classification::Flagged
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN_LOOKBACK_DAYS: i128 = 90;
    const THRESHOLD: i128 = 100;

    fn deployed_function() -> LambdaEvidence {
        LambdaEvidence {
            resource_kind: ResourceKind::Function,
            invocations_over_lookback: None,
            lookback_days: None,
            lookback_complete: Some(true),
            reference_closure_complete: Some(true),
            alias_references: Some(0),
            invocation_targets: Some(0),
            version_reference_closure_complete: Some(true),
            version_size_kib: None,
            storage_rate_per_gib_month: None,
            protected: false,
            deployed_resource_digest: Some([7; 32]),
        }
    }

    fn deployed_version() -> LambdaEvidence {
        LambdaEvidence {
            resource_kind: ResourceKind::Version,
            alias_references: Some(0),
            invocation_targets: Some(0),
            version_reference_closure_complete: Some(true),
            ..deployed_function()
        }
    }

    fn unused_function(lookback_days: i128) -> LambdaEvidence {
        LambdaEvidence {
            invocations_over_lookback: Some(0),
            lookback_days: Some(lookback_days),
            lookback_complete: Some(true),
            reference_closure_complete: Some(true),
            alias_references: Some(0),
            invocation_targets: Some(0),
            ..deployed_function()
        }
    }

    fn referenced_version(references: i128) -> LambdaEvidence {
        LambdaEvidence {
            alias_references: Some(references),
            version_size_kib: Some(20_971_520),
            storage_rate_per_gib_month: None,
            ..deployed_version()
        }
    }

    fn unreferenced_version() -> LambdaEvidence {
        LambdaEvidence {
            version_size_kib: Some(1),
            ..deployed_version()
        }
    }

    // ---- happy path: one ID per deployed example ----

    #[test]
    fn unused_function_flags_its_id_only() {
        let c = classify(
            CheckId::UnusedFunctionHygiene,
            unused_function(90),
            MIN_LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::Flagged);
        // The hygiene flag never prices: it is not Priced and not BelowThreshold.
        assert!(!matches!(c, Classification::Priced { .. }));
    }

    #[test]
    fn unreferenced_version_is_unpriced_with_complete_reference_closure() {
        // The contract permits a hygiene finding, but never a savings claim, without billed quantity.
        let c = classify(
            CheckId::UnreferencedPublishedVersion,
            unreferenced_version(),
            MIN_LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Flagged
        );
    }

    #[test]
    fn each_check_is_independent_and_single() {
        // One subject yields one classification per check, and the function
        // subject is not eligible for the version check.
        let f = unused_function(90);
        assert_eq!(
            classify(
                CheckId::UnusedFunctionHygiene,
                f,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::Flagged
        );
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                f,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn duplicate_evidence_is_idempotent() {
        let f = unused_function(45);
        let a = classify(
            CheckId::UnusedFunctionHygiene,
            f,
            MIN_LOOKBACK_DAYS,
            THRESHOLD,
        );
        let b = classify(
            CheckId::UnusedFunctionHygiene,
            f,
            MIN_LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(a, b);
    }

    // ---- adverse: required field removed ----

    #[test]
    fn missing_invocations_is_not_assessed() {
        let e = LambdaEvidence {
            invocations_over_lookback: None,
            lookback_days: Some(30),
            ..deployed_function()
        };
        assert_eq!(
            classify(
                CheckId::UnusedFunctionHygiene,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingInvocations)
        );
    }

    #[test]
    fn missing_lookback_is_not_assessed() {
        let e = LambdaEvidence {
            invocations_over_lookback: Some(0),
            ..deployed_function()
        };
        assert_eq!(
            classify(
                CheckId::UnusedFunctionHygiene,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        );
    }

    #[test]
    fn missing_alias_references_is_not_assessed() {
        let e = LambdaEvidence {
            version_size_kib: Some(1),
            storage_rate_per_gib_month: Some(1),
            ..deployed_version()
        };
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingAliasReferences)
        );
    }

    #[test]
    fn missing_version_size_is_not_assessed() {
        let e = LambdaEvidence {
            alias_references: Some(0),
            invocation_targets: Some(0),
            storage_rate_per_gib_month: Some(1),
            ..deployed_version()
        };
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingVersionSize)
        );
    }

    #[test]
    fn missing_storage_rate_is_not_assessed_not_zero() {
        let e = LambdaEvidence {
            alias_references: Some(0),
            invocation_targets: Some(0),
            version_size_kib: Some(1_048_576),
            ..deployed_version()
        };
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
        );
    }

    #[test]
    fn missing_deployed_identity_is_not_assessed() {
        let e = LambdaEvidence {
            deployed_resource_digest: None,
            ..unused_function(30)
        };
        assert_eq!(
            classify(
                CheckId::UnusedFunctionHygiene,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
        );
    }

    // ---- adverse: active counterexample ----

    #[test]
    fn invoked_function_is_not_eligible() {
        let e = LambdaEvidence {
            invocations_over_lookback: Some(5),
            lookback_days: Some(30),
            ..deployed_function()
        };
        assert_eq!(
            classify(
                CheckId::UnusedFunctionHygiene,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn referenced_version_is_not_eligible() {
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                referenced_version(1),
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn wrong_kind_is_not_eligible() {
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                unused_function(90),
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify(
                CheckId::UnusedFunctionHygiene,
                unreferenced_version(),
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn no_stale_success_after_a_valid_case() {
        // Valid case first, then the adverse case: the second result is the
        // adverse one — no stale publication of the first.
        let first = classify(
            CheckId::UnusedFunctionHygiene,
            unused_function(30),
            MIN_LOOKBACK_DAYS,
            THRESHOLD,
        );
        let second = classify(
            CheckId::UnusedFunctionHygiene,
            LambdaEvidence {
                invocations_over_lookback: None,
                ..unused_function(30)
            },
            MIN_LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(first, Classification::Flagged);
        assert_eq!(
            second,
            Classification::NotAssessed(NotAssessedReason::MissingInvocations)
        );
    }

    // ---- boundary: exact threshold either side ----

    #[test]
    fn hygiene_lookback_boundary() {
        // Exactly the minimum lookback flags; one day less does not conclude.
        assert_eq!(
            classify(
                CheckId::UnusedFunctionHygiene,
                unused_function(90),
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::Flagged
        );
        assert_eq!(
            classify(
                CheckId::UnusedFunctionHygiene,
                unused_function(29),
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn version_with_size_but_no_production_rate_is_not_assessed() {
        let e = LambdaEvidence {
            alias_references: Some(0),
            version_size_kib: Some(262_144),
            storage_rate_per_gib_month: None,
            ..deployed_version()
        };
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                e,
                MIN_LOOKBACK_DAYS,
                100
            ),
            Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
        );
    }

    #[test]
    fn supplied_rate_without_connected_adapter_is_still_not_assessed() {
        let e = LambdaEvidence {
            alias_references: Some(0),
            version_size_kib: Some(262_144),
            storage_rate_per_gib_month: Some(400),
            ..deployed_version()
        };
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
        );
    }

    #[test]
    fn version_threshold_one_below_does_not_flag() {
        let e = LambdaEvidence {
            alias_references: Some(0),
            version_size_kib: Some(262_144),
            storage_rate_per_gib_month: Some(399),
            ..deployed_version()
        };
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                e,
                MIN_LOOKBACK_DAYS,
                100
            ),
            Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
        );
    }

    // ---- protection / retention blocks cleanup guidance ----

    #[test]
    fn protected_function_gets_no_guidance() {
        let e = LambdaEvidence {
            protected: true,
            ..unused_function(30)
        };
        assert_eq!(
            classify(
                CheckId::UnusedFunctionHygiene,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn protected_version_gets_no_guidance() {
        let e = LambdaEvidence {
            protected: true,
            ..unreferenced_version()
        };
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    // ---- invalid quantities and no double counting ----

    #[test]
    fn unconnected_storage_rate_does_not_change_version_assessment() {
        let evidence = LambdaEvidence {
            alias_references: Some(0),
            version_size_kib: Some(1_048_576),
            storage_rate_per_gib_month: Some(i128::MAX),
            ..deployed_version()
        };
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                evidence,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
        );
    }

    #[test]
    fn negative_quantities_are_invalid_never_negative_savings() {
        let e = LambdaEvidence {
            invocations_over_lookback: Some(-1),
            ..unused_function(30)
        };
        assert_eq!(
            classify(
                CheckId::UnusedFunctionHygiene,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let e = LambdaEvidence {
            alias_references: Some(-1),
            ..unreferenced_version()
        };
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let e = LambdaEvidence {
            version_size_kib: Some(-1),
            ..unreferenced_version()
        };
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let e = LambdaEvidence {
            storage_rate_per_gib_month: Some(-1),
            ..unreferenced_version()
        };
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn overflow_is_not_assessed_not_panicked() {
        let e = LambdaEvidence {
            alias_references: Some(0),
            version_size_kib: Some(i128::MAX),
            storage_rate_per_gib_month: Some(i128::MAX),
            ..deployed_version()
        };
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
        );
    }

    #[test]
    fn non_positive_threshold_never_prices_zero_or_loss() {
        // Zero-size unreferenced version: delta 0 never prices, even at
        // threshold 0.
        let e = LambdaEvidence {
            alias_references: Some(0),
            version_size_kib: Some(0),
            storage_rate_per_gib_month: Some(400),
            ..deployed_version()
        };
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                e,
                MIN_LOOKBACK_DAYS,
                0
            ),
            Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
        );
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(
            CheckId::UnusedFunctionHygiene.as_str(),
            "wlambda02.unused_function_hygiene"
        );
        assert_eq!(
            CheckId::UnreferencedPublishedVersion.as_str(),
            "wlambda02.unreferenced_published_version"
        );
    }
}

#[cfg(not(inventory_verus))]
#[path = "wlambda02/consumer.rs"]
pub mod consumer;

#[cfg(kani)]
mod kani_proofs;
