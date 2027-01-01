#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
pub mod consumer;

#[path = "ws308/flux_core.rs"]
pub mod flux_core;

#[cfg(inventory_verus)]
macro_rules! ws308_constants {
    ($($item:item)*) => { verus! { $($item)* } };
}

#[cfg(not(inventory_verus))]
macro_rules! ws308_constants {
    ($($item:item)*) => { $($item)* };
}

ws308_constants! {
pub const EARLY_DELETION_MINIMUM_AGE_DAYS: u64 = 30;
pub const GLACIER_MINIMUM_AGE_DAYS: u64 = 90;
pub const DEEP_ARCHIVE_MINIMUM_AGE_DAYS: u64 = 180;
pub const EARLY_DELETION_LOOKBACK_DAYS: u64 = 366;
pub const S3_EVIDENCE_SOURCE: &str = "s3:CloudTrailDataEvents+s3:Inventory+cur:GetCostAndUsage";
pub const CURRENCY: &str = "USD";
pub const BILLING_PERIOD: &str = "monthly";
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observed<T> {
    Known(T),
    Missing,
    Partial,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    EarlyDeletionFees,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        "s3.early_deletion_fees"
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageClass {
    Standard,
    StandardInfrequentAccess,
    OneZoneInfrequentAccess,
    GlacierInstantRetrieval,
    GlacierFlexibleRetrieval,
    GlacierDeepArchive,
}

#[cfg(inventory_verus)]
verus! {
pub open spec fn minimum_age_days_spec(storage: StorageClass) -> u64 {
    match storage {
        StorageClass::Standard => 0,
        StorageClass::StandardInfrequentAccess | StorageClass::OneZoneInfrequentAccess => EARLY_DELETION_MINIMUM_AGE_DAYS,
        StorageClass::GlacierInstantRetrieval | StorageClass::GlacierFlexibleRetrieval => GLACIER_MINIMUM_AGE_DAYS,
        StorageClass::GlacierDeepArchive => DEEP_ARCHIVE_MINIMUM_AGE_DAYS,
    }
}
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == minimum_age_days_spec(storage)))]
#[must_use]
pub fn minimum_age_days(storage: StorageClass) -> u64 {
    match storage {
        StorageClass::Standard => 0,
        StorageClass::StandardInfrequentAccess | StorageClass::OneZoneInfrequentAccess => {
            EARLY_DELETION_MINIMUM_AGE_DAYS
        }
        StorageClass::GlacierInstantRetrieval | StorageClass::GlacierFlexibleRetrieval => {
            GLACIER_MINIMUM_AGE_DAYS
        }
        StorageClass::GlacierDeepArchive => DEEP_ARCHIVE_MINIMUM_AGE_DAYS,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct S3Evidence {
    pub created_at_epoch_day: Observed<u64>,
    pub deleted_at_epoch_day: Observed<u64>,
    pub observed_at_epoch_day: u64,
    pub storage_class: Observed<StorageClass>,
    pub cur_charge_minor: Observed<i128>,
    pub complete_evidence: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingClass {
    Waste,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingReason {
    EarlyDeletionFee,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PredicateObserved {
    AgeDays(u64),
    MinimumAgeDays(u64),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    NoObservedFee,
    PredicateFalse {
        observed: PredicateObserved,
        threshold_or_counterexample: PredicateObserved,
    },
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingCreatedAt,
    MissingDeletedAt,
    MissingStorageClass,
    MissingCurCharge,
    InvalidObservation,
    InvalidCurCharge,
    OutsideLookback,
    IncompleteEvidence,
    EvidenceSourceMismatch,
    InvalidSubjectKind,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    Finding {
        class: FindingClass,
        reason: FindingReason,
    },
    NoFinding(NoFindingReason),
    NotAssessed(NotAssessedReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicClaimReason {
    NoVerifiedOpportunity,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    IncurredCost {
        observed_charge_minor: i128,
        currency: &'static str,
        period: &'static str,
    },
    NoEconomicClaim(NoEconomicClaimReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceSummary {
    pub created_at_epoch_day: Option<u64>,
    pub deleted_at_epoch_day: Option<u64>,
    pub age_days: Option<u64>,
    pub observed_charge_minor: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckResult {
    pub id: CheckId,
    pub disposition: Disposition,
    pub evidence: EvidenceSummary,
    pub economic_effect: EconomicEffect,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckPolicy {
    pub id: CheckId,
    pub source: &'static str,
    pub minimum_age_days: u64,
    pub lookback_days: u64,
    pub eligible_storage_classes: &'static [StorageClass],
    pub quantity_unit: &'static str,
    pub signal: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub static S3_POLICIES: [CheckPolicy; 1] = [CheckPolicy {
    id: CheckId::EarlyDeletionFees,
    source: S3_EVIDENCE_SOURCE,
    minimum_age_days: EARLY_DELETION_MINIMUM_AGE_DAYS,
    lookback_days: EARLY_DELETION_LOOKBACK_DAYS,
    eligible_storage_classes: &[
        StorageClass::StandardInfrequentAccess,
        StorageClass::OneZoneInfrequentAccess,
        StorageClass::GlacierInstantRetrieval,
        StorageClass::GlacierFlexibleRetrieval,
        StorageClass::GlacierDeepArchive,
    ],
    quantity_unit: "observed CUR charge in USD minor units; never estimated savings",
    signal: "exact positive CUR early-deletion fee line joined to object storage class and deletion timestamp",
    exclusions: "standard storage class; missing or partial object/deletion/CUR evidence; charges without exact object attribution",
    remediation: "owner reviews lifecycle policy; no deletion or lifecycle mutation is implied",
}];

#[cfg(inventory_verus)]
verus! {

pub open spec fn result_spec(
    ev: S3Evidence,
    age_days: Option<u64>,
    disposition: Disposition,
    economic_effect: EconomicEffect,
) -> CheckResult {
    CheckResult {
        id: CheckId::EarlyDeletionFees,
        disposition,
        evidence: EvidenceSummary {
            created_at_epoch_day: match ev.created_at_epoch_day {
                Observed::Known(value) => Some(value),
                Observed::Missing | Observed::Partial => None,
            },
            deleted_at_epoch_day: match ev.deleted_at_epoch_day {
                Observed::Known(value) => Some(value),
                Observed::Missing | Observed::Partial => None,
            },
            age_days,
            observed_charge_minor: match ev.cur_charge_minor {
                Observed::Known(value) => Some(value),
                Observed::Missing | Observed::Partial => None,
            },
        },
        economic_effect,
    }
}

pub open spec fn no_claim_spec() -> EconomicEffect {
    EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
}

pub open spec fn classify_spec(ev: S3Evidence) -> CheckResult {
    if !ev.complete_evidence {
        result_spec(ev, None, Disposition::NotAssessed(NotAssessedReason::IncompleteEvidence), no_claim_spec())
    } else {
        match (ev.created_at_epoch_day, ev.deleted_at_epoch_day) {
            (Observed::Missing | Observed::Partial, _) => result_spec(ev, None, Disposition::NotAssessed(NotAssessedReason::MissingCreatedAt), no_claim_spec()),
            (_, Observed::Missing | Observed::Partial) => result_spec(ev, None, Disposition::NotAssessed(NotAssessedReason::MissingDeletedAt), no_claim_spec()),
            (Observed::Known(created), Observed::Known(deleted)) => match ev.storage_class {
                Observed::Missing | Observed::Partial => result_spec(ev, None, Disposition::NotAssessed(NotAssessedReason::MissingStorageClass), no_claim_spec()),
                Observed::Known(storage_class) => {
                    if created > deleted || deleted > ev.observed_at_epoch_day {
                        result_spec(ev, None, Disposition::NotAssessed(NotAssessedReason::InvalidObservation), no_claim_spec())
                    } else if ev.observed_at_epoch_day - deleted > EARLY_DELETION_LOOKBACK_DAYS {
                        result_spec(ev, None, Disposition::NotAssessed(NotAssessedReason::OutsideLookback), no_claim_spec())
                    } else {
                        let age = (deleted - created) as u64;
                        let minimum = minimum_age_days_spec(storage_class);
                        match storage_class {
                            StorageClass::Standard => result_spec(ev, Some(age), Disposition::NoFinding(NoFindingReason::NotEligible), no_claim_spec()),
                            _ =>
                                match ev.cur_charge_minor {
                                    Observed::Missing | Observed::Partial => result_spec(ev, Some(age), Disposition::NotAssessed(NotAssessedReason::MissingCurCharge), no_claim_spec()),
                                    Observed::Known(charge) if charge < 0 => result_spec(ev, Some(age), Disposition::NotAssessed(NotAssessedReason::InvalidCurCharge), no_claim_spec()),
                                    Observed::Known(_) if age >= minimum => result_spec(
                                        ev, Some(age),
                                        Disposition::NoFinding(NoFindingReason::PredicateFalse {
                                            observed: PredicateObserved::AgeDays(age),
                                            threshold_or_counterexample: PredicateObserved::MinimumAgeDays(minimum),
                                        }), no_claim_spec(),
                                    ),
                                    Observed::Known(0) => result_spec(ev, Some(age), Disposition::NoFinding(NoFindingReason::NoObservedFee), no_claim_spec()),
                                    Observed::Known(charge) => result_spec(
                                        ev, Some(age),
                                        Disposition::Finding { class: FindingClass::Waste, reason: FindingReason::EarlyDeletionFee },
                                        EconomicEffect::IncurredCost {
                                            observed_charge_minor: charge,
                                            currency: CURRENCY,
                                            period: BILLING_PERIOD,
                                        },
                                    ),
                                }
                        }
                    }
                }
            }
        }
    }
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == result_spec(ev, age_days, disposition, economic_effect)))]
fn result(
    ev: S3Evidence,
    age_days: Option<u64>,
    disposition: Disposition,
    economic_effect: EconomicEffect,
) -> CheckResult {
    CheckResult {
        id: CheckId::EarlyDeletionFees,
        disposition,
        evidence: EvidenceSummary {
            created_at_epoch_day: match ev.created_at_epoch_day {
                Observed::Known(value) => Some(value),
                Observed::Missing | Observed::Partial => None,
            },
            deleted_at_epoch_day: match ev.deleted_at_epoch_day {
                Observed::Known(value) => Some(value),
                Observed::Missing | Observed::Partial => None,
            },
            age_days,
            observed_charge_minor: match ev.cur_charge_minor {
                Observed::Known(value) => Some(value),
                Observed::Missing | Observed::Partial => None,
            },
        },
        economic_effect,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(ev)))]
#[must_use]
pub fn classify(ev: S3Evidence) -> CheckResult {
    if !ev.complete_evidence {
        return result(
            ev,
            None,
            Disposition::NotAssessed(NotAssessedReason::IncompleteEvidence),
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
        );
    }
    let created = match ev.created_at_epoch_day {
        Observed::Known(value) => value,
        Observed::Missing | Observed::Partial => {
            return result(
                ev,
                None,
                Disposition::NotAssessed(NotAssessedReason::MissingCreatedAt),
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
            );
        }
    };
    let deleted = match ev.deleted_at_epoch_day {
        Observed::Known(value) => value,
        Observed::Missing | Observed::Partial => {
            return result(
                ev,
                None,
                Disposition::NotAssessed(NotAssessedReason::MissingDeletedAt),
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
            );
        }
    };
    let storage_class = match ev.storage_class {
        Observed::Known(value) => value,
        Observed::Missing | Observed::Partial => {
            return result(
                ev,
                None,
                Disposition::NotAssessed(NotAssessedReason::MissingStorageClass),
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
            );
        }
    };
    if created > deleted || deleted > ev.observed_at_epoch_day {
        return result(
            ev,
            None,
            Disposition::NotAssessed(NotAssessedReason::InvalidObservation),
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
        );
    }
    let Some(days_since_delete) = ev.observed_at_epoch_day.checked_sub(deleted) else {
        return result(
            ev,
            None,
            Disposition::NotAssessed(NotAssessedReason::InvalidObservation),
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
        );
    };
    if days_since_delete > EARLY_DELETION_LOOKBACK_DAYS {
        return result(
            ev,
            None,
            Disposition::NotAssessed(NotAssessedReason::OutsideLookback),
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
        );
    }
    let Some(age) = deleted.checked_sub(created) else {
        return result(
            ev,
            None,
            Disposition::NotAssessed(NotAssessedReason::InvalidObservation),
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
        );
    };
    let minimum = minimum_age_days(storage_class);
    match storage_class {
        StorageClass::Standard => result(
            ev,
            Some(age),
            Disposition::NoFinding(NoFindingReason::NotEligible),
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
        ),
        _ => match ev.cur_charge_minor {
            Observed::Missing | Observed::Partial => result(
                ev,
                Some(age),
                Disposition::NotAssessed(NotAssessedReason::MissingCurCharge),
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
            ),
            Observed::Known(charge) if charge < 0 => result(
                ev,
                Some(age),
                Disposition::NotAssessed(NotAssessedReason::InvalidCurCharge),
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
            ),
            Observed::Known(_) if age >= minimum => result(
                ev,
                Some(age),
                Disposition::NoFinding(NoFindingReason::PredicateFalse {
                    observed: PredicateObserved::AgeDays(age),
                    threshold_or_counterexample: PredicateObserved::MinimumAgeDays(minimum),
                }),
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
            ),
            Observed::Known(0) => result(
                ev,
                Some(age),
                Disposition::NoFinding(NoFindingReason::NoObservedFee),
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
            ),
            Observed::Known(charge) => result(
                ev,
                Some(age),
                Disposition::Finding {
                    class: FindingClass::Waste,
                    reason: FindingReason::EarlyDeletionFee,
                },
                EconomicEffect::IncurredCost {
                    observed_charge_minor: charge,
                    currency: CURRENCY,
                    period: BILLING_PERIOD,
                },
            ),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evidence(
        created: Observed<u64>,
        deleted: Observed<u64>,
        charge: Observed<i128>,
    ) -> S3Evidence {
        S3Evidence {
            created_at_epoch_day: created,
            deleted_at_epoch_day: deleted,
            observed_at_epoch_day: 100,
            storage_class: Observed::Known(StorageClass::StandardInfrequentAccess),
            cur_charge_minor: charge,
            complete_evidence: true,
        }
    }

    #[test]
    fn glacier_thresholds_apply_per_storage_class_and_preserve_observed_fees() {
        for (storage, days) in [
            (StorageClass::GlacierInstantRetrieval, 90),
            (StorageClass::GlacierFlexibleRetrieval, 90),
            (StorageClass::GlacierDeepArchive, 180),
        ] {
            assert!(S3_POLICIES[0].eligible_storage_classes.contains(&storage));
            assert_eq!(minimum_age_days(storage), days);
            let mut ev = evidence(
                Observed::Known(1),
                Observed::Known(days),
                Observed::Known(7),
            );
            ev.observed_at_epoch_day = 200;
            ev.storage_class = Observed::Known(storage);
            assert!(matches!(
                classify(ev).economic_effect,
                EconomicEffect::IncurredCost {
                    observed_charge_minor: 7,
                    ..
                }
            ));
            ev.created_at_epoch_day = Observed::Known(0);
            assert_eq!(
                classify(ev).disposition,
                Disposition::NoFinding(NoFindingReason::PredicateFalse {
                    observed: PredicateObserved::AgeDays(days),
                    threshold_or_counterexample: PredicateObserved::MinimumAgeDays(days),
                })
            );
        }
    }

    #[test]
    fn exact_charge_before_minimum_is_only_incurred_cost() {
        let result = classify(evidence(
            Observed::Known(90),
            Observed::Known(100),
            Observed::Known(1),
        ));
        assert_eq!(result.id, CheckId::EarlyDeletionFees);
        assert_eq!(
            result.disposition,
            Disposition::Finding {
                class: FindingClass::Waste,
                reason: FindingReason::EarlyDeletionFee,
            }
        );
        assert_eq!(
            result.economic_effect,
            EconomicEffect::IncurredCost {
                observed_charge_minor: 1,
                currency: CURRENCY,
                period: BILLING_PERIOD,
            }
        );
    }

    #[test]
    fn minimum_age_without_charge_is_no_finding() {
        let result = classify(evidence(
            Observed::Known(70),
            Observed::Known(100),
            Observed::Known(1),
        ));
        assert_eq!(
            result.disposition,
            Disposition::NoFinding(NoFindingReason::PredicateFalse {
                observed: PredicateObserved::AgeDays(30),
                threshold_or_counterexample: PredicateObserved::MinimumAgeDays(
                    EARLY_DELETION_MINIMUM_AGE_DAYS
                ),
            })
        );
        assert_eq!(
            result.economic_effect,
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
        );
    }

    #[test]
    fn missing_delete_or_cur_line_is_not_assessed() {
        for ev in [
            evidence(Observed::Known(90), Observed::Missing, Observed::Known(1)),
            evidence(Observed::Known(90), Observed::Known(100), Observed::Missing),
        ] {
            let result = classify(ev);
            assert!(matches!(result.disposition, Disposition::NotAssessed(_)));
            assert_eq!(
                result.economic_effect,
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
            );
        }
    }
}
