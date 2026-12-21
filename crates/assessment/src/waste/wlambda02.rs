//! wlambda02 — Lambda unused-function hygiene and unreferenced published
//! version waste checks. Pure, deterministic, table-driven; no I/O.
//!
//! Two stable IDs, isolated per subject:
//!
//! - `wlambda02.unused_function_hygiene`: a deployed `AWS::Lambda::Function`
//!   with proven zero invocations over a proven lookback at least the minimum
//!   flag hygiene (cleanup guidance). A hygiene flag NEVER produces a billing
//!   claim: the result is [`Classification::Flagged`], never `Priced`.
//! - `wlambda02.unreferenced_published_version`: a published
//!   `AWS::Lambda::Version` referenced by no alias and no invocation target,
//!   whose retention costs provable version storage. The priced component is
//!   the computed monthly storage cost itself, joined only on proven
//!   quantities.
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
    /// Alias/trigger reference count for a published version; `None` unobserved.
    pub alias_references: Option<i128>,
    /// Provisioned version code size in whole KiB; `None` unobserved.
    pub version_size_kib: Option<i128>,
    /// Monthly storage rate per GiB for published versions, proven from the
    /// price list; `None` unresolved.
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
    MissingAliasReferences,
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

/// Every proven quantity must be non-negative; absent means unknown, not zero.
#[verifier::opaque]
pub open spec fn quantities_valid_spec(e: LambdaEvidence) -> bool {
    opt_nonneg(e.invocations_over_lookback)
        && opt_nonneg(e.lookback_days)
        && opt_nonneg(e.alias_references)
        && opt_nonneg(e.version_size_kib)
        && opt_nonneg(e.storage_rate_per_gib_month)
}

/// The single threshold decision for the priced version check: a strictly
/// positive delta at or above the threshold flags; anything else does not.
pub open spec fn threshold_classification_spec(delta: int, threshold: int) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// The either-side invariant for every delta/threshold pair.
pub open spec fn either_side(delta: int, threshold: int) -> bool {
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

/// Monthly storage cost of one unreferenced published version.
pub open spec fn version_storage_delta_spec(size_kib: int, rate: int) -> int {
    (size_kib * rate) / 1_048_576
}

/// Classification for the unused-function-hygiene ID, mirroring the cargo
/// ordering exactly: identity, kind eligibility, protection, invocations,
/// lookback, minimum-lookback threshold, zero-invocation signal.
#[verifier::opaque]
pub open spec fn classify_hygiene_spec(e: LambdaEvidence, min_lookback_days: int) -> Classification {
    if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if e.resource_kind != ResourceKind::Function {
        Classification::NotEligible
    } else if e.protected {
        Classification::NotEligible
    } else {
        match e.invocations_over_lookback {
            None => Classification::NotAssessed(NotAssessedReason::MissingInvocations),
            Some(invocations) => match e.lookback_days {
                None => Classification::NotAssessed(NotAssessedReason::MissingLookback),
                Some(lookback) => {
                    if invocations < 0 || lookback < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else if lookback < min_lookback_days {
                        Classification::NotEligible
                    } else if invocations == 0 {
                        Classification::Flagged
                    } else {
                        Classification::NotEligible
                    }
                }
            },
        }
    }
}

/// Classification for the unreferenced-published-version ID: identity, kind
/// eligibility, protection, references, then the priced storage delta.
#[verifier::opaque]
pub open spec fn classify_version_spec(
    e: LambdaEvidence,
    threshold: int,
) -> Classification {
    if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if e.resource_kind != ResourceKind::Version {
        Classification::NotEligible
    } else if e.protected {
        Classification::NotEligible
    } else {
        match e.alias_references {
            None => Classification::NotAssessed(NotAssessedReason::MissingAliasReferences),
            Some(references) => {
                if references < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                } else if references > 0 {
                    Classification::NotEligible
                } else {
                    match e.version_size_kib {
                        None => {
                            Classification::NotAssessed(NotAssessedReason::MissingVersionSize)
                        }
                        Some(size_kib) => match e.storage_rate_per_gib_month {
                            None => Classification::NotAssessed(
                                NotAssessedReason::MissingStorageRate,
                            ),
                            Some(rate) => {
                                if size_kib < 0 || rate < 0 {
                                    Classification::NotAssessed(
                                        NotAssessedReason::InvalidQuantity,
                                    )
                                } else if size_kib * rate > 170141183460469231731687303715884105727 {
                                    Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                                } else {
                                    threshold_classification_spec(
                                        version_storage_delta_spec(size_kib, rate),
                                        threshold,
                                    )
                                }
                            }
                        },
                    }
                }
            }
        }
    }
}

/// One (check, subject) classification, mirroring cargo `classify` exactly.
#[verifier::opaque]
pub open spec fn classify_spec(
    check: CheckId,
    e: LambdaEvidence,
    min_lookback_days: int,
    threshold: int,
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
    /// Alias/trigger reference count for a published version; `None` unobserved.
    pub alias_references: Option<i128>,
    /// Proven version code size in whole KiB; `None` unobserved.
    pub version_size_kib: Option<i128>,
    /// Monthly storage rate per GiB for published versions, proven from the
    /// price list; `None` unresolved.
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
    /// The alias/trigger reference count was not observed.
    MissingAliasReferences,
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
    Priced {
        monthly_savings: i128,
    },
    /// Delta computed but strictly below the flag threshold.
    BelowThreshold {
        delta: i128,
    },
    /// Hygiene-only flag: cleanup guidance, no billing claim ever.
    Flagged,
    /// Evidence insufficient — unknown, no savings claim.
    NotAssessed(NotAssessedReason),
    /// Subject does not match this check, is invoked/referenced, or is protected.
    NotEligible,
}

/// Every proven quantity must be non-negative; absent means unknown, not zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == quantities_valid_spec(e),
))]
fn quantities_valid(e: LambdaEvidence) -> bool {
    const fn opt_nonneg(value: Option<i128>) -> bool {
        match value {
            Some(v) => v >= 0,
            None => true,
        }
    }
    opt_nonneg(e.invocations_over_lookback)
        && opt_nonneg(e.lookback_days)
        && opt_nonneg(e.alias_references)
        && opt_nonneg(e.version_size_kib)
        && opt_nonneg(e.storage_rate_per_gib_month)
}

/// The single threshold decision: a strictly positive delta at or above the
/// threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero or a loss into a
/// savings claim.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(delta, threshold),
))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// Monthly storage cost of one unreferenced published version, in whole USD
/// micros: `size_kib * rate_per_gib_month / 1_048_576`. Overflow-checked.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(delta) => delta == version_storage_delta_spec(size_kib, rate),
        Err(_) => size_kib.checked_mul(rate).is_none(),
    },
))]
fn version_storage_delta(size_kib: i128, rate: i128) -> Result<i128, NotAssessedReason> {
    size_kib
        .checked_mul(rate)
        .ok_or(NotAssessedReason::ArithmeticOverflow)?
        .checked_div(1_048_576)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

/// Classify one subject against one check. `NotEligible` when the subject kind
/// does not match, is invoked/referenced, or is protected; `NotAssessed` when
/// required evidence is missing; otherwise the hygiene flag or the priced
/// storage delta decides.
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
    proof! { reveal(classify_spec); }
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
    proof! { reveal(classify_hygiene_spec); }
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
    let invocations = match e.invocations_over_lookback {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingInvocations),
    };
    let lookback = match e.lookback_days {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingLookback),
    };
    if invocations < 0 || lookback < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if lookback < min_lookback_days {
        // Short observation window: no hygiene conclusion either way.
        return Classification::NotEligible;
    }
    if invocations == 0 {
        Classification::Flagged
    } else {
        // Active counterexample: the function is invoked, no match.
        Classification::NotEligible
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_version_spec(e, threshold),
))]
fn classify_version(e: LambdaEvidence, threshold: i128) -> Classification {
    proof! { reveal(classify_version_spec); }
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
    if references < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if references > 0 {
        // Active counterexample: the version is referenced, no match.
        return Classification::NotEligible;
    }
    let size_kib = match e.version_size_kib {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingVersionSize),
    };
    let rate = match e.storage_rate_per_gib_month {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
    };
    if size_kib < 0 || rate < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    match version_storage_delta(size_kib, rate) {
        Ok(delta) => threshold_classification(delta, threshold),
        Err(reason) => Classification::NotAssessed(reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN_LOOKBACK_DAYS: i128 = 30;
    const THRESHOLD: i128 = 100;

    fn deployed_function() -> LambdaEvidence {
        LambdaEvidence {
            resource_kind: ResourceKind::Function,
            invocations_over_lookback: None,
            lookback_days: None,
            alias_references: None,
            version_size_kib: None,
            storage_rate_per_gib_month: None,
            protected: false,
            deployed_resource_digest: Some([7; 32]),
        }
    }

    fn deployed_version() -> LambdaEvidence {
        LambdaEvidence {
            resource_kind: ResourceKind::Version,
            ..deployed_function()
        }
    }

    fn unused_function(lookback_days: i128) -> LambdaEvidence {
        LambdaEvidence {
            invocations_over_lookback: Some(0),
            lookback_days: Some(lookback_days),
            ..deployed_function()
        }
    }

    fn referenced_version(references: i128) -> LambdaEvidence {
        LambdaEvidence {
            alias_references: Some(references),
            version_size_kib: Some(20_971_520),
            storage_rate_per_gib_month: Some(6_291_456),
            ..deployed_version()
        }
    }

    /// 20 GiB of published version storage at the proven rate: the priced
    /// component is the storage cost itself.
    fn priced_version() -> LambdaEvidence {
        referenced_version(0)
    }

    // ---- happy path: one ID per deployed example ----

    #[test]
    fn unused_function_flags_its_id_only() {
        let c = classify(
            CheckId::UnusedFunctionHygiene,
            unused_function(30),
            MIN_LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::Flagged);
        // The hygiene flag never prices: it is not Priced and not BelowThreshold.
        assert!(!matches!(c, Classification::Priced { .. }));
    }

    #[test]
    fn unreferenced_version_prices_its_id_only() {
        // 20 GiB @ 6_291_456 micros/GiB-mo => 20 * 6_291_456 = 125_829_120 micros.
        let c = classify(
            CheckId::UnreferencedPublishedVersion,
            priced_version(),
            MIN_LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 125_829_120
            }
        );
    }

    #[test]
    fn each_check_is_independent_and_single() {
        // One subject yields one classification per check, and the function
        // subject is not eligible for the version check.
        let f = unused_function(30);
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
                unused_function(30),
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify(
                CheckId::UnusedFunctionHygiene,
                priced_version(),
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
                unused_function(30),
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
    fn version_threshold_exact_equality_flags() {
        // size 262_144 KiB (256 GiB) @ 400 micros/KiB-equivalent rate:
        // delta = 262_144 * rate / 1_048_576 == threshold exactly.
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
                100
            ),
            Classification::Priced {
                monthly_savings: 100
            }
        );
    }

    #[test]
    fn version_threshold_one_below_does_not_flag() {
        // delta = 262_144 * 400 / 1_048_576 = 100; one micros less => 99.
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
            Classification::BelowThreshold { delta: 99 }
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
            ..priced_version()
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
            ..priced_version()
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
            ..priced_version()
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
            ..priced_version()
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
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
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
            Classification::BelowThreshold { delta: 0 }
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
