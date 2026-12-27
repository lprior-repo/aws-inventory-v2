#[cfg(inventory_verus)]
use vstd::prelude::*;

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
    LatestVersion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaEvidence {
    pub resource_kind: ResourceKind,
    pub invocations_over_lookback: Option<i128>,
    pub lookback_days: Option<i128>,
    pub lookback_complete: Option<bool>,
    pub reference_closure_complete: Option<bool>,
    pub alias_references: Option<i128>,
    pub invocation_targets: Option<i128>,
    pub version_reference_closure_complete: Option<bool>,
    pub version_size_kib: Option<i128>,
    pub storage_rate_per_gib_month: Option<i128>,
    pub protected: bool,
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
    ConflictingEvidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    Flagged,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn some_positive(value: Option<i128>) -> bool {
    match value {
        Some(v) => v > 0,
        None => false,
    }
}

pub open spec fn some_nonzero(value: Option<i128>) -> bool {
    match value {
        Some(v) => v != 0,
        None => false,
    }
}

pub open spec fn some_below(value: Option<i128>, floor: i128) -> bool {
    match value {
        Some(v) => v < floor,
        None => false,
    }
}

pub open spec fn lookback_floor(min_lookback_days: i128) -> i128 {
    if min_lookback_days > 90 {
        min_lookback_days
    } else {
        90
    }
}

pub open spec fn quantities_valid_spec(e: LambdaEvidence) -> bool {
    opt_nonneg(e.invocations_over_lookback)
        && opt_nonneg(e.lookback_days)
        && opt_nonneg(e.alias_references)
        && opt_nonneg(e.invocation_targets)
        && opt_nonneg(e.version_size_kib)
}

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

}

#[path = "wlambda02/flux_core.rs"]
mod flux_core;

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    UnusedFunctionHygiene,
    UnreferencedPublishedVersion,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnusedFunctionHygiene => "wlambda02.unused_function_hygiene",
            CheckId::UnreferencedPublishedVersion => "wlambda02.unreferenced_published_version",
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    Function,
    Version,
    LatestVersion,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaEvidence {
    pub resource_kind: ResourceKind,
    pub invocations_over_lookback: Option<i128>,
    pub lookback_days: Option<i128>,
    pub lookback_complete: Option<bool>,
    pub reference_closure_complete: Option<bool>,
    pub alias_references: Option<i128>,
    pub invocation_targets: Option<i128>,
    pub version_reference_closure_complete: Option<bool>,
    pub version_size_kib: Option<i128>,
    pub storage_rate_per_gib_month: Option<i128>,
    pub protected: bool,
    pub deployed_resource_digest: Option<[u8; 32]>,
}

#[cfg(not(inventory_verus))]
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
    ConflictingEvidence,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    Flagged,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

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

    #[test]
    fn unused_function_flags_without_a_billing_claim() {
        let c = assess_hygiene(unused_function(90));
        assert_eq!(c, Classification::Flagged);
    }

    #[test]
    fn unreferenced_version_flags_without_size_or_price() {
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

    #[test]
    fn hygiene_lookback_boundary() {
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
