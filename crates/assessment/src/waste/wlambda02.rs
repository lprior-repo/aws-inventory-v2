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
//!   published `AWS::Lambda::Version` (never `$LATEST`) referenced by no alias,
//!   event mapping or API target
//!   in a complete reference scope. The flag is cleanup guidance for owner
//!   retention review; no storage size, price or savings is claimed.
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
    /// A published, immutable version: the only version kind this check flags.
    Version,
    /// `$LATEST`, the mutable unpublished version. It is never eligible for
    /// version retention guidance.
    LatestVersion,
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
    /// Provisioned version code size in whole KiB; `None` unobserved. Evidence
    /// only: it never gates a classification.
    pub version_size_kib: Option<i128>,
    /// Retained Lambda version storage price. Unused by classification: no
    /// price-list adapter is connected to this slice, so no savings are claimed.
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
    InvalidQuantity,
    /// Rows for one (check, subject) disagree.
    ConflictingEvidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Proven monthly savings. No classifier in this slice produces it; the
    /// savings pipeline consumes it once a production price adapter exists.
    Priced { monthly_savings: i128 },
    /// Cleanup guidance with no billing claim.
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

/// `Some(v)` with `v > 0`.
pub open spec fn some_positive(value: Option<i128>) -> bool {
    match value {
        Some(v) => v > 0,
        None => false,
    }
}

/// `Some(v)` with `v != 0`.
pub open spec fn some_nonzero(value: Option<i128>) -> bool {
    match value {
        Some(v) => v != 0,
        None => false,
    }
}

/// `Some(v)` with `v < floor`.
pub open spec fn some_below(value: Option<i128>, floor: i128) -> bool {
    match value {
        Some(v) => v < floor,
        None => false,
    }
}

/// The hygiene lookback floor: the stricter of the caller's minimum and 90 days.
pub open spec fn lookback_floor(min_lookback_days: i128) -> i128 {
    if min_lookback_days > 90 {
        min_lookback_days
    } else {
        90
    }
}

/// Every observed usage or size quantity must be non-negative.
pub open spec fn quantities_valid_spec(e: LambdaEvidence) -> bool {
    opt_nonneg(e.invocations_over_lookback)
        && opt_nonneg(e.lookback_days)
        && opt_nonneg(e.alias_references)
        && opt_nonneg(e.invocation_targets)
        && opt_nonneg(e.version_size_kib)
}

/// Classification for the unused-function-hygiene ID, mirroring the cargo
/// ordering exactly: identity, kind eligibility, protection, invocations,
/// lookback presence, zero-invocation signal, completeness, references,
/// targets, then the minimum-lookback requirement.
pub open spec fn classify_hygiene_spec(
    e: LambdaEvidence,
    min_lookback_days: i128,
) -> Classification {
    if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if e.resource_kind != ResourceKind::Function || e.protected {
        Classification::NotEligible
    } else if e.invocations_over_lookback.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingInvocations)
    } else if e.lookback_days.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    } else if some_nonzero(e.invocations_over_lookback) {
        Classification::NotEligible
    } else if e.lookback_complete.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingLookbackCompleteness)
    } else if e.lookback_complete == Some(false) {
        Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
    } else if e.reference_closure_complete.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure)
    } else if e.reference_closure_complete == Some(false) {
        Classification::NotAssessed(NotAssessedReason::IncompleteReferenceClosure)
    } else if e.alias_references.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingAliasReferences)
    } else if some_positive(e.alias_references) {
        Classification::NotEligible
    } else if e.invocation_targets.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets)
    } else if some_positive(e.invocation_targets) {
        Classification::NotEligible
    } else if some_below(e.lookback_days, lookback_floor(min_lookback_days)) {
        Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
    } else {
        Classification::Flagged
    }
}

/// Classification for the unreferenced-published-version ID: identity, kind
/// eligibility, protection, alias and target references, and both reference
/// closures. No size or price gate: a complete unreferenced version is a
/// cleanup flag without a savings claim.
pub open spec fn classify_version_spec(e: LambdaEvidence) -> Classification {
    if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if e.resource_kind != ResourceKind::Version || e.protected {
        Classification::NotEligible
    } else if e.alias_references.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingAliasReferences)
    } else if some_positive(e.alias_references) {
        Classification::NotEligible
    } else if e.reference_closure_complete.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure)
    } else if e.reference_closure_complete == Some(false) {
        Classification::NotAssessed(NotAssessedReason::IncompleteReferenceClosure)
    } else if e.version_reference_closure_complete.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingVersionReferenceClosure)
    } else if e.version_reference_closure_complete == Some(false) {
        Classification::NotAssessed(NotAssessedReason::IncompleteVersionReferenceClosure)
    } else if e.invocation_targets.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets)
    } else if some_positive(e.invocation_targets) {
        Classification::NotEligible
    } else {
        Classification::Flagged
    }
}

/// One (check, subject) classification, mirroring cargo `classify` exactly.
pub open spec fn classify_spec(
    check: CheckId,
    e: LambdaEvidence,
    min_lookback_days: i128,
) -> Classification {
    if !quantities_valid_spec(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match check {
            CheckId::UnusedFunctionHygiene => classify_hygiene_spec(e, min_lookback_days),
            CheckId::UnreferencedPublishedVersion => classify_version_spec(e),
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
    /// A published, immutable version: the only version kind this check flags.
    Version,
    /// `$LATEST`, the mutable unpublished version. It is never eligible for
    /// version retention guidance.
    LatestVersion,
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
    /// Proven version code size in whole KiB; `None` unobserved. Evidence
    /// only: it never gates a classification.
    pub version_size_kib: Option<i128>,
    /// Retained Lambda version storage price. Unused by classification: no
    /// price-list adapter is connected to this slice, so no savings are claimed.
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
    /// The observation window is incomplete: it has missing days or covers
    /// fewer than the required complete period.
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
    /// A proven quantity is negative.
    InvalidQuantity,
    /// Rows for one (check, subject) disagree.
    ConflictingEvidence,
}

/// The outcome for one (check, subject) pair.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Proven monthly savings. No classifier in this slice produces it; the
    /// savings pipeline consumes it once a production price adapter exists.
    Priced { monthly_savings: i128 },
    /// Cleanup guidance with no billing claim.
    Flagged,
    /// Evidence insufficient — unknown, no savings claim.
    NotAssessed(NotAssessedReason),
    /// Subject does not match this check, is invoked/referenced, or is protected.
    NotEligible,
}

/// `None` or a non-negative value; Verus-visible so `quantities_valid` has a spec to prove.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == opt_nonneg(value),
))]
fn opt_nonneg_exec(value: Option<i128>) -> bool {
    match value {
        Some(v) => flux_core::quantity_is_nonnegative(v),
        None => true,
    }
}

/// The hygiene lookback floor: the stricter of the caller's minimum and 90 days.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == lookback_floor(min_lookback_days),
))]
fn lookback_floor_exec(min_lookback_days: i128) -> i128 {
    if min_lookback_days > 90 {
        min_lookback_days
    } else {
        90
    }
}

/// Every observed usage or size quantity must be non-negative; absent price is not an input.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == quantities_valid_spec(e),
))]
fn quantities_valid(e: LambdaEvidence) -> bool {
    opt_nonneg_exec(e.invocations_over_lookback)
        && opt_nonneg_exec(e.lookback_days)
        && opt_nonneg_exec(e.alias_references)
        && opt_nonneg_exec(e.invocation_targets)
        && opt_nonneg_exec(e.version_size_kib)
}

/// Classify one subject against one check. `NotEligible` when the subject kind
/// does not match, is invoked/referenced, or is protected; `NotAssessed` when
/// required evidence is missing; otherwise the hygiene or version flag is returned.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, min_lookback_days),
))]
pub fn classify(check: CheckId, e: LambdaEvidence, min_lookback_days: i128) -> Classification {
    if !quantities_valid(e) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    match check {
        CheckId::UnusedFunctionHygiene => classify_hygiene(e, min_lookback_days),
        CheckId::UnreferencedPublishedVersion => classify_version(e),
    }
}

/// True for the function kind; a match keeps the kind test transparent to Verus.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (kind == ResourceKind::Function),
))]
fn is_function(kind: ResourceKind) -> bool {
    match kind {
        ResourceKind::Function => true,
        ResourceKind::Version | ResourceKind::LatestVersion => false,
    }
}

/// True for the version kind; a match keeps the kind test transparent to Verus.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (kind == ResourceKind::Version),
))]
fn is_version(kind: ResourceKind) -> bool {
    match kind {
        ResourceKind::Version => true,
        ResourceKind::Function | ResourceKind::LatestVersion => false,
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
    if !is_function(e.resource_kind) || e.protected {
        return Classification::NotEligible;
    }
    let invocations = match e.invocations_over_lookback {
        Some(invocations) => invocations,
        None => return Classification::NotAssessed(NotAssessedReason::MissingInvocations),
    };
    let lookback = match e.lookback_days {
        Some(lookback) => lookback,
        None => return Classification::NotAssessed(NotAssessedReason::MissingLookback),
    };
    if invocations != 0 {
        return Classification::NotEligible;
    }
    match e.lookback_complete {
        None => return Classification::NotAssessed(NotAssessedReason::MissingLookbackCompleteness),
        Some(false) => return Classification::NotAssessed(NotAssessedReason::IncompleteLookback),
        Some(true) => {}
    }
    match e.reference_closure_complete {
        None => return Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure),
        Some(false) => {
            return Classification::NotAssessed(NotAssessedReason::IncompleteReferenceClosure);
        }
        Some(true) => {}
    }
    match e.alias_references {
        None => return Classification::NotAssessed(NotAssessedReason::MissingAliasReferences),
        Some(references) if references > 0 => return Classification::NotEligible,
        Some(_) => {}
    }
    match e.invocation_targets {
        None => return Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets),
        Some(targets) if targets > 0 => return Classification::NotEligible,
        Some(_) => {}
    }
    if !flux_core::unused_function_observation_matches(
        invocations,
        lookback,
        lookback_floor_exec(min_lookback_days),
    ) {
        return Classification::NotAssessed(NotAssessedReason::IncompleteLookback);
    }
    Classification::Flagged
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_version_spec(e),
))]
fn classify_version(e: LambdaEvidence) -> Classification {
    if e.deployed_resource_digest.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity);
    }
    if !is_version(e.resource_kind) || e.protected {
        return Classification::NotEligible;
    }
    match e.alias_references {
        None => return Classification::NotAssessed(NotAssessedReason::MissingAliasReferences),
        Some(references) if references > 0 => return Classification::NotEligible,
        Some(_) => {}
    }
    match e.reference_closure_complete {
        None => return Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure),
        Some(false) => {
            return Classification::NotAssessed(NotAssessedReason::IncompleteReferenceClosure);
        }
        Some(true) => {}
    }
    match e.version_reference_closure_complete {
        None => {
            return Classification::NotAssessed(NotAssessedReason::MissingVersionReferenceClosure);
        }
        Some(false) => {
            return Classification::NotAssessed(
                NotAssessedReason::IncompleteVersionReferenceClosure,
            );
        }
        Some(true) => {}
    }
    match e.invocation_targets {
        None => return Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets),
        Some(targets) if targets > 0 => return Classification::NotEligible,
        Some(_) => {}
    }
    Classification::Flagged
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN_LOOKBACK_DAYS: i128 = 90;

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
            ..deployed_version()
        }
    }

    fn unreferenced_version() -> LambdaEvidence {
        deployed_version()
    }

    fn assess_hygiene(e: LambdaEvidence) -> Classification {
        classify(CheckId::UnusedFunctionHygiene, e, MIN_LOOKBACK_DAYS)
    }

    fn assess_version(e: LambdaEvidence) -> Classification {
        classify(CheckId::UnreferencedPublishedVersion, e, MIN_LOOKBACK_DAYS)
    }

    // ---- happy path: one ID per deployed example ----

    #[test]
    fn unused_function_flags_without_a_billing_claim() {
        let c = assess_hygiene(unused_function(90));
        assert_eq!(c, Classification::Flagged);
    }

    #[test]
    fn unreferenced_version_flags_without_size_or_price() {
        // Neither a size nor a storage rate is required for the cleanup flag.
        assert_eq!(
            assess_version(unreferenced_version()),
            Classification::Flagged
        );
        let sized = LambdaEvidence {
            version_size_kib: Some(262_144),
            storage_rate_per_gib_month: Some(400),
            ..unreferenced_version()
        };
        assert_eq!(assess_version(sized), Classification::Flagged);
    }

    #[test]
    fn each_check_is_independent_and_single() {
        let f = unused_function(90);
        assert_eq!(assess_hygiene(f), Classification::Flagged);
        assert_eq!(assess_version(f), Classification::NotEligible);
    }

    #[test]
    fn duplicate_evidence_is_idempotent() {
        let f = unused_function(45);
        assert_eq!(assess_hygiene(f), assess_hygiene(f));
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
            assess_hygiene(e),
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
            assess_hygiene(e),
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        );
    }

    #[test]
    fn missing_alias_references_is_not_assessed() {
        let e = LambdaEvidence {
            alias_references: None,
            ..deployed_version()
        };
        assert_eq!(
            assess_version(e),
            Classification::NotAssessed(NotAssessedReason::MissingAliasReferences)
        );
    }

    #[test]
    fn missing_version_reference_closure_is_not_assessed() {
        let e = LambdaEvidence {
            version_reference_closure_complete: None,
            ..unreferenced_version()
        };
        assert_eq!(
            assess_version(e),
            Classification::NotAssessed(NotAssessedReason::MissingVersionReferenceClosure)
        );
    }

    #[test]
    fn incomplete_version_reference_closure_is_not_assessed() {
        let e = LambdaEvidence {
            version_reference_closure_complete: Some(false),
            ..unreferenced_version()
        };
        assert_eq!(
            assess_version(e),
            Classification::NotAssessed(NotAssessedReason::IncompleteVersionReferenceClosure)
        );
    }

    #[test]
    fn missing_invocation_targets_is_not_assessed() {
        let e = LambdaEvidence {
            invocation_targets: None,
            ..unreferenced_version()
        };
        assert_eq!(
            assess_version(e),
            Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets)
        );
    }

    #[test]
    fn missing_deployed_identity_is_not_assessed() {
        let e = LambdaEvidence {
            deployed_resource_digest: None,
            ..unused_function(30)
        };
        assert_eq!(
            assess_hygiene(e),
            Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
        );
    }

    #[test]
    fn missing_lookback_completeness_is_not_assessed() {
        let e = LambdaEvidence {
            lookback_complete: None,
            ..unused_function(90)
        };
        assert_eq!(
            assess_hygiene(e),
            Classification::NotAssessed(NotAssessedReason::MissingLookbackCompleteness)
        );
    }

    #[test]
    fn incomplete_lookback_is_not_assessed() {
        let e = LambdaEvidence {
            lookback_complete: Some(false),
            ..unused_function(90)
        };
        assert_eq!(
            assess_hygiene(e),
            Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
        );
    }

    #[test]
    fn missing_hygiene_reference_closure_is_not_assessed() {
        let e = LambdaEvidence {
            reference_closure_complete: None,
            ..unused_function(90)
        };
        assert_eq!(
            assess_hygiene(e),
            Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure)
        );
    }

    #[test]
    fn incomplete_hygiene_reference_closure_is_not_assessed() {
        let e = LambdaEvidence {
            reference_closure_complete: Some(false),
            ..unused_function(90)
        };
        assert_eq!(
            assess_hygiene(e),
            Classification::NotAssessed(NotAssessedReason::IncompleteReferenceClosure)
        );
    }

    #[test]
    fn missing_hygiene_invocation_targets_is_not_assessed() {
        let e = LambdaEvidence {
            invocation_targets: None,
            ..unused_function(90)
        };
        assert_eq!(
            assess_hygiene(e),
            Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets)
        );
    }

    #[test]
    fn invocation_target_makes_function_not_eligible() {
        let e = LambdaEvidence {
            invocation_targets: Some(1),
            ..unused_function(90)
        };
        assert_eq!(assess_hygiene(e), Classification::NotEligible);
    }

    #[test]
    fn missing_version_reference_closure_is_not_assessed_for_references() {
        let e = LambdaEvidence {
            reference_closure_complete: None,
            ..unreferenced_version()
        };
        assert_eq!(
            assess_version(e),
            Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure)
        );
    }

    #[test]
    fn incomplete_version_reference_closure_for_references_is_not_assessed() {
        let e = LambdaEvidence {
            reference_closure_complete: Some(false),
            ..unreferenced_version()
        };
        assert_eq!(
            assess_version(e),
            Classification::NotAssessed(NotAssessedReason::IncompleteReferenceClosure)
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
        assert_eq!(assess_hygiene(e), Classification::NotEligible);
    }

    #[test]
    fn referenced_version_is_not_eligible() {
        assert_eq!(
            assess_version(referenced_version(1)),
            Classification::NotEligible
        );
    }

    #[test]
    fn invocation_target_makes_version_not_eligible() {
        let e = LambdaEvidence {
            invocation_targets: Some(1),
            ..unreferenced_version()
        };
        assert_eq!(assess_version(e), Classification::NotEligible);
    }

    #[test]
    fn wrong_kind_is_not_eligible() {
        assert_eq!(
            assess_version(unused_function(90)),
            Classification::NotEligible
        );
        assert_eq!(
            assess_hygiene(unreferenced_version()),
            Classification::NotEligible
        );
    }

    #[test]
    fn latest_version_is_never_eligible_even_with_no_references() {
        let latest = LambdaEvidence {
            resource_kind: ResourceKind::LatestVersion,
            ..unreferenced_version()
        };
        assert_eq!(assess_version(latest), Classification::NotEligible);
    }

    #[test]
    fn no_stale_success_after_a_valid_case() {
        // Valid case first, then the adverse case: the second result is the
        // adverse one — no stale publication of the first.
        let first = assess_hygiene(unused_function(90));
        let second = assess_hygiene(LambdaEvidence {
            invocations_over_lookback: None,
            ..unused_function(90)
        });
        assert_eq!(first, Classification::Flagged);
        assert_eq!(
            second,
            Classification::NotAssessed(NotAssessedReason::MissingInvocations)
        );
    }

    // ---- boundary: minimum lookback either side ----

    #[test]
    fn hygiene_lookback_boundary() {
        // Exactly the minimum lookback flags; one day less is not a complete period.
        assert_eq!(assess_hygiene(unused_function(90)), Classification::Flagged);
        assert_eq!(
            assess_hygiene(unused_function(89)),
            Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
        );
        assert_eq!(
            assess_hygiene(unused_function(29)),
            Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
        );
    }

    // ---- protection / retention blocks cleanup guidance ----

    #[test]
    fn protected_function_gets_no_guidance() {
        let e = LambdaEvidence {
            protected: true,
            ..unused_function(90)
        };
        assert_eq!(assess_hygiene(e), Classification::NotEligible);
    }

    #[test]
    fn protected_version_gets_no_guidance() {
        let e = LambdaEvidence {
            protected: true,
            ..unreferenced_version()
        };
        assert_eq!(assess_version(e), Classification::NotEligible);
    }

    // ---- invalid quantities ----

    #[test]
    fn negative_quantities_are_invalid_never_negative_savings() {
        let e = LambdaEvidence {
            invocations_over_lookback: Some(-1),
            lookback_days: Some(90),
            ..deployed_function()
        };
        assert_eq!(
            assess_hygiene(e),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let e = LambdaEvidence {
            alias_references: Some(-1),
            ..unreferenced_version()
        };
        assert_eq!(
            assess_version(e),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let e = LambdaEvidence {
            version_size_kib: Some(-1),
            ..unreferenced_version()
        };
        assert_eq!(
            assess_version(e),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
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
