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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaEvidence {
    pub resource_kind: ResourceKind,
    pub invocations_over_lookback: Option<i128>,
    pub lookback_days: Option<i128>,
    pub alias_references: Option<i128>,
    pub invocation_targets: Option<i128>,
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
    MissingAliasReferences,
    MissingInvocationTargets,
    MissingVersionSize,
    MissingStorageRate,
    MissingBilledStorageEvidence,
    InvalidQuantity,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    Flagged,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[verifier::opaque]
pub open spec fn quantities_valid_spec(e: LambdaEvidence) -> bool {
    opt_nonnegative_spec(e.invocations_over_lookback)
        && opt_nonnegative_spec(e.lookback_days)
        && opt_nonnegative_spec(e.alias_references)
        && opt_nonnegative_spec(e.invocation_targets)
        && opt_nonnegative_spec(e.version_size_kib)
        && opt_nonnegative_spec(e.storage_rate_per_gib_month)
}

pub open spec fn opt_nonnegative_spec(value: Option<i128>) -> bool {
    match value {
        Some(quantity) => quantity >= 0,
        None => true,
    }
}

pub open spec fn threshold_classification_spec(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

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


pub open spec fn classify_hygiene_spec(e: LambdaEvidence, min_lookback_days: i128) -> Classification {
    if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else {
        match e.resource_kind {
            ResourceKind::Version => Classification::NotEligible,
            ResourceKind::Function => {
                if e.protected {
                    Classification::NotEligible
                } else if !quantities_valid_spec(e) {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                } else {
                    match e.invocations_over_lookback {
                        None => Classification::NotAssessed(NotAssessedReason::MissingInvocations),
                        Some(invocations) => match e.lookback_days {
                            None => Classification::NotAssessed(NotAssessedReason::MissingLookback),
                            Some(lookback) => {
                                if lookback < min_lookback_days {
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
        }
    }
}

pub open spec fn classify_version_spec(
    e: LambdaEvidence,
    threshold: i128,
) -> Classification {
    if !quantities_valid_spec(e) || threshold < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else {
        match e.resource_kind {
            ResourceKind::Function => Classification::NotEligible,
            ResourceKind::Version => {
                if e.protected {
                    Classification::NotEligible
                } else if e.version_size_kib.is_none() {
                    Classification::NotAssessed(NotAssessedReason::MissingVersionSize)
                } else {
                    match (e.invocation_targets, e.alias_references) {
                        (Some(targets), _) if targets > 0 => Classification::NotEligible,
                        (_, Some(references)) if references > 0 => Classification::NotEligible,
                        _ if e.storage_rate_per_gib_month.is_none() => {
                            Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
                        }
                        (None, _) => {
                            Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets)
                        }
                        (Some(_), None) => {
                            Classification::NotAssessed(NotAssessedReason::MissingAliasReferences)
                        }
                        (Some(_), Some(_)) => Classification::NotAssessed(
                            NotAssessedReason::MissingBilledStorageEvidence,
                        ),
                    }
                }
            }
        }
    }
}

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
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaEvidence {
    pub resource_kind: ResourceKind,
    pub invocations_over_lookback: Option<i128>,
    pub lookback_days: Option<i128>,
    pub alias_references: Option<i128>,
    pub invocation_targets: Option<i128>,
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
    MissingAliasReferences,
    MissingInvocationTargets,
    MissingVersionSize,
    MissingStorageRate,
    MissingBilledStorageEvidence,
    InvalidQuantity,
    ArithmeticOverflow,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    Flagged,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == quantities_valid_spec(e),
))]
fn quantities_valid(e: LambdaEvidence) -> bool {
    #[cfg(inventory_verus)]
    verus_exec_expr! { proof {
        reveal(quantities_valid_spec);
    } };
    (match e.invocations_over_lookback {
        Some(value) => flux_core::quantity_is_nonnegative(value),
        None => true,
    }) && (match e.lookback_days {
        Some(value) => flux_core::quantity_is_nonnegative(value),
        None => true,
    }) && (match e.alias_references {
        Some(value) => flux_core::quantity_is_nonnegative(value),
        None => true,
    }) && (match e.invocation_targets {
        Some(value) => flux_core::quantity_is_nonnegative(value),
        None => true,
    }) && (match e.version_size_kib {
        Some(value) => flux_core::version_size_is_admissible(value),
        None => true,
    }) && (match e.storage_rate_per_gib_month {
        Some(value) => flux_core::quantity_is_nonnegative(value),
        None => true,
    })
}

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
    #[cfg(inventory_verus)]
    verus_exec_expr! { proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
    } };
    if !quantities_valid(e) {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            reveal(classify_spec);
            reveal(quantities_valid_spec);
            reveal(opt_nonnegative_spec);
            assert(!quantities_valid_spec(e));
        } };
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let result = match check {
        CheckId::UnusedFunctionHygiene => classify_hygiene(e, min_lookback_days),
        CheckId::UnreferencedPublishedVersion => classify_version(e, threshold),
    };
    #[cfg(inventory_verus)]
    verus_exec_expr! { proof {
        assert(result == classify_spec(check, e, min_lookback_days, threshold));
    } };
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_hygiene_spec(e, min_lookback_days),
))]
fn classify_hygiene(e: LambdaEvidence, min_lookback_days: i128) -> Classification {
    #[cfg(inventory_verus)]
    verus_exec_expr! { proof {
        reveal(classify_hygiene_spec);
        reveal(quantities_valid_spec);
    } };
    if e.deployed_resource_digest.is_none() {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            reveal(classify_hygiene_spec);
            assert(classify_hygiene_spec(e, min_lookback_days)
                == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity));
        } };
        return Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity);
    }
    match e.resource_kind {
        ResourceKind::Version => {
            #[cfg(inventory_verus)]
            verus_exec_expr! { proof {
                reveal(classify_hygiene_spec);
                assert(classify_hygiene_spec(e, min_lookback_days) == Classification::NotEligible);
            } };
            return Classification::NotEligible;
        }
        ResourceKind::Function => {}
    }
    if e.protected {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            reveal(classify_hygiene_spec);
            assert(e.protected);
            assert(classify_hygiene_spec(e, min_lookback_days) == Classification::NotEligible);
        } };
        return Classification::NotEligible;
    }
    if !quantities_valid(e) {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            reveal(classify_hygiene_spec);
            reveal(quantities_valid_spec);
            reveal(opt_nonnegative_spec);
            assert(!quantities_valid_spec(e));
            assert(classify_hygiene_spec(e, min_lookback_days)
                == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
        } };
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let result = match (e.invocations_over_lookback, e.lookback_days) {
        (None, _) => Classification::NotAssessed(NotAssessedReason::MissingInvocations),
        (Some(_), None) => Classification::NotAssessed(NotAssessedReason::MissingLookback),
        (Some(invocations), Some(lookback)) => {
            if flux_core::unused_function_observation_matches(
                invocations,
                lookback,
                min_lookback_days,
            ) {
                Classification::Flagged
            } else {
                Classification::NotEligible
            }
        }
    };
    #[cfg(inventory_verus)]
    verus_exec_expr! { proof {
        assert(result == classify_hygiene_spec(e, min_lookback_days));
    } };
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_version_spec(e, threshold),
))]
fn classify_version(e: LambdaEvidence, threshold: i128) -> Classification {
    #[cfg(inventory_verus)]
    verus_exec_expr! { proof {
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
    } };
    if !quantities_valid(e) || threshold < 0 {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            reveal(classify_version_spec);
            reveal(quantities_valid_spec);
            reveal(opt_nonnegative_spec);
            assert(classify_version_spec(e, threshold)
                == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
        } };
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if e.deployed_resource_digest.is_none() {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            reveal(classify_version_spec);
            assert(classify_version_spec(e, threshold)
                == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity));
        } };
        return Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity);
    }
    match e.resource_kind {
        ResourceKind::Function => {
            #[cfg(inventory_verus)]
            verus_exec_expr! { proof {
                reveal(classify_version_spec);
                assert(classify_version_spec(e, threshold) == Classification::NotEligible);
            } };
            return Classification::NotEligible;
        }
        ResourceKind::Version => {}
    }
    if e.protected {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            reveal(classify_version_spec);
            assert(classify_version_spec(e, threshold) == Classification::NotEligible);
        } };
        return Classification::NotEligible;
    }
    if e.version_size_kib.is_none() {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            reveal(classify_version_spec);
            assert(classify_version_spec(e, threshold)
                == Classification::NotAssessed(NotAssessedReason::MissingVersionSize));
        } };
        return Classification::NotAssessed(NotAssessedReason::MissingVersionSize);
    }
    let result = match (e.invocation_targets, e.alias_references) {
        (Some(targets), _) if !flux_core::version_has_no_invocation_targets(targets) => {
            Classification::NotEligible
        }
        (_, Some(references)) if !flux_core::version_has_no_references(references) => {
            Classification::NotEligible
        }
        _ if e.storage_rate_per_gib_month.is_none() => {
            Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
        }
        (None, _) => Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets),
        (Some(_), None) => Classification::NotAssessed(NotAssessedReason::MissingAliasReferences),
        (Some(_), Some(_)) => Classification::NotAssessed(
            NotAssessedReason::MissingBilledStorageEvidence,
        ),
    };
    #[cfg(inventory_verus)]
    verus_exec_expr! { proof {
        assert(result == classify_version_spec(e, threshold));
    } };
    result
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
            invocation_targets: None,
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
            invocation_targets: Some(0),
            version_size_kib: Some(20_971_520),
            storage_rate_per_gib_month: Some(400),
            ..deployed_version()
        }
    }

    fn version_with_invocation_targets(targets: Option<i128>) -> LambdaEvidence {
        LambdaEvidence {
            invocation_targets: targets,
            ..unreferenced_version()
        }
    }

    fn unreferenced_version() -> LambdaEvidence {
        referenced_version(0)
    }

    #[test]
    fn unused_function_flags_its_id_only() {
        let c = classify(
            CheckId::UnusedFunctionHygiene,
            unused_function(30),
            MIN_LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::Flagged);
        assert!(!matches!(c, Classification::Priced { .. }));
    }

    #[test]
    fn unreferenced_version_without_billed_storage_evidence_is_unpriced() {
        let c = classify(
            CheckId::UnreferencedPublishedVersion,
            unreferenced_version(),
            MIN_LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence)
        );
    }

    #[test]
    fn each_check_is_independent_and_single() {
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
            invocation_targets: Some(0),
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
    fn missing_storage_rate_is_not_assessed_for_billed_cost() {
        let e = LambdaEvidence {
            alias_references: Some(0),
            invocation_targets: Some(0),
            version_size_kib: Some(262_144),
            storage_rate_per_gib_month: None,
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
    fn missing_per_version_invocation_evidence_is_not_assessed() {
        let e = LambdaEvidence {
            alias_references: Some(0),
            invocation_targets: None,
            version_size_kib: Some(1_048_576),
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
            classify(
                CheckId::UnusedFunctionHygiene,
                e,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
        );
    }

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
    fn active_invocation_target_rejects_version() {
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                version_with_invocation_targets(Some(1)),
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn per_version_alias_reference_blocks_cleanup() {
        let evidence = LambdaEvidence {
            alias_references: Some(1),
            invocation_targets: Some(1),
            ..unreferenced_version()
        };
        assert_eq!(
            classify(
                CheckId::UnreferencedPublishedVersion,
                evidence,
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn missing_aggregate_invocation_inventory_is_not_assessed() {
        let evidence = LambdaEvidence {
            storage_rate_per_gib_month: Some(400),
            ..version_with_invocation_targets(None)
        };
        let result = classify(
            CheckId::UnreferencedPublishedVersion,
            evidence,
            MIN_LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            result,
            Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets)
        );
        let recovered = classify(
            CheckId::UnreferencedPublishedVersion,
            LambdaEvidence {
                storage_rate_per_gib_month: Some(400),
                ..version_with_invocation_targets(Some(0))
            },
            MIN_LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            recovered,
            Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence)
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
                unreferenced_version(),
                MIN_LOOKBACK_DAYS,
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn no_stale_success_after_a_valid_case() {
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

    #[test]
    fn hygiene_lookback_boundary() {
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
    fn version_with_size_but_no_version_specific_reference_is_not_assessed() {
        let e = LambdaEvidence {
            alias_references: Some(0),
            invocation_targets: Some(0),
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
    fn supplied_rate_cannot_replace_version_specific_reference_evidence() {
        let e = LambdaEvidence {
            alias_references: Some(0),
            invocation_targets: None,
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
            Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets)
        );
    }

    #[test]
    fn version_rate_cannot_replace_version_specific_reference_evidence() {
        let e = LambdaEvidence {
            alias_references: Some(0),
            invocation_targets: None,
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
            Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets)
        );
    }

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

    #[test]
    fn unconnected_storage_rate_does_not_change_version_assessment() {
        let evidence = LambdaEvidence {
            alias_references: Some(0),
            invocation_targets: Some(0),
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
            Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence)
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
            invocation_targets: Some(0),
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
            Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence)
        );
    }

    #[test]
    fn non_positive_threshold_never_prices_zero_or_loss() {
        let e = LambdaEvidence {
            alias_references: Some(0),
            invocation_targets: Some(0),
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
            Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence)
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
