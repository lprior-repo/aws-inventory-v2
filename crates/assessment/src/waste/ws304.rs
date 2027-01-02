#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "ws304/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ColdIaObjects,
    ArchiveRetrievalBreakeven,
}

impl CheckId {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ColdIaObjects => "s3.cold_ia_objects",
            Self::ArchiveRetrievalBreakeven => "s3.archive_retrieval_break_even",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageClass {
    Standard,
    StandardIa,
    OneZoneIa,
    GlacierFlexibleRetrieval,
    DeepArchive,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectEvidence {
    pub subject_id: i128,
    pub storage_class: StorageClass,
    pub scope_complete: bool,
    pub object_age_days: Option<u32>,
    pub access_log_days_complete: Option<u8>,
    pub accesses_in_window: Option<u64>,
    pub retrieval_log_days_complete: Option<u8>,
    pub retrieval_volume_milligi_b: Option<u64>,
    pub billed_gib_month_milli: Option<u64>,
    pub current_rate_micros_per_gib_month: Option<u64>,
    pub candidate_rate_micros_per_gib_month: Option<u64>,
    pub retrieval_rate_micros_per_gib: Option<u64>,
    pub minimum_duration_days: Option<u32>,
    pub remaining_minimum_charge_micros: Option<u64>,
    pub retention_locked: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingClass {
    Waste,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    PredicateFalse,
    NoPositiveSavings,
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingDependencyScope,
    MissingObjectAge,
    MissingAccessLogs,
    IncompleteAccessLogs {
        required_days: u8,
        complete_days: u8,
    },
    MissingAccessCount,
    MissingRetrievalLogs,
    IncompleteRetrievalLogs {
        required_days: u8,
        complete_days: u8,
    },
    MissingRetrievalVolume,
    MissingRetrievalRate,
    MissingMinimumDuration,
    MissingMinimumDurationQuote,
    MissingBilledQuantity,
    MissingCurrentPriceQuote,
    MissingCandidatePriceQuote,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    Finding { class: FindingClass },
    NoFinding(NoFindingReason),
    NotAssessed(NotAssessedReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteSource {
    SyntheticFixture,
    Catalog,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicClaimReason {
    NoVerifiedOpportunity,
    NoPositiveSavings,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    AvoidableSavings {
        amount_micros: u64,
        quote_source: QuoteSource,
    },
    NoEconomicClaim(NoEconomicClaimReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    CompareStandardIa,
    CompareArchiveAndRestore,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckResult {
    pub id: CheckId,
    pub disposition: Disposition,
    pub economic_effect: EconomicEffect,
    pub remediation: Option<Remediation>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyRow {
    pub id: CheckId,
    pub eligible_kind: &'static str,
    pub eligible_classes: &'static [StorageClass],
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub predicate: &'static str,
    pub exclusions: &'static str,
    pub remediation: Remediation,
}

const IA_CLASSES: [StorageClass; 2] = [StorageClass::StandardIa, StorageClass::OneZoneIa];
const ARCHIVE_CLASSES: [StorageClass; 2] = [
    StorageClass::GlacierFlexibleRetrieval,
    StorageClass::DeepArchive,
];

const COLD_IA_ROW: PolicyRow = PolicyRow {
    id: CheckId::ColdIaObjects,
    eligible_kind: "s3-object",
    eligible_classes: &IA_CLASSES,
    aws_source: "S3 inventory/access logs plus storage-class metadata and matching synthetic/catalog quote",
    units: "GB-month, retrieval GB, access age days",
    evidenced_signal: "object age at least 30d and zero accesses in a complete 90d window",
    predicate: "age_days >= 30 && accesses_in_complete_90d == 0 && standard_cost > ia_storage_cost + retrieval_fee + remaining_minimum_charge",
    exclusions: "active access, retrieval fee and minimum duration; owner compares same-period total before tier change",
    remediation: Remediation::CompareStandardIa,
};

const ARCHIVE_ROW: PolicyRow = PolicyRow {
    id: CheckId::ArchiveRetrievalBreakeven,
    eligible_kind: "s3-object",
    eligible_classes: &ARCHIVE_CLASSES,
    aws_source: "S3 inventory/access logs plus storage/retrieval/minimum-duration quote",
    units: "GB-month, retrieval GB, USD/period",
    evidenced_signal: "archive storage plus retrieval and remaining minimum-duration charge is below current storage cost",
    predicate: "age_days >= minimum_duration_days && current_cost > archive_cost + retrieval_cost + remaining_minimum_charge",
    exclusions: "unknown restore fee/minimum duration; owner compares total cost and restore latency",
    remediation: Remediation::CompareArchiveAndRestore,
};

pub const POLICY_TABLE: [PolicyRow; 2] = [COLD_IA_ROW, ARCHIVE_ROW];
pub const MAX_WS304_OBJECTS: usize = 512;
pub const REQUIRED_ACCESS_LOG_DAYS: u8 = 90;
pub const COLD_IA_MINIMUM_AGE_DAYS: u32 = 30;

#[must_use]
pub const fn row_for(check: CheckId) -> PolicyRow {
    match check {
        CheckId::ColdIaObjects => COLD_IA_ROW,
        CheckId::ArchiveRetrievalBreakeven => ARCHIVE_ROW,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (CheckResult {
    id,
    disposition,
    economic_effect,
    remediation,
})))]
fn result(
    id: CheckId,
    disposition: Disposition,
    economic_effect: EconomicEffect,
    remediation: Option<Remediation>,
) -> CheckResult {
    CheckResult {
        id,
        disposition,
        economic_effect,
        remediation,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == EconomicEffect::NoEconomicClaim(reason),
))]
fn no_claim(reason: NoEconomicClaimReason) -> EconomicEffect {
    EconomicEffect::NoEconomicClaim(reason)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (quantity_milli as int * rate_micros as int <= u64::MAX as int - 999),
    result.is_some() ==> result->Some_0 as int ==
        (quantity_milli as int * rate_micros as int + 999) / 1000,
    (quantity_milli == 1000 && rate_micros == 20_000 ==> result == Some(20_000)),
    (quantity_milli == 1000 && rate_micros == 12_000 ==> result == Some(12_000)),
    (quantity_milli == 1000 && rate_micros == 4_000 ==> result == Some(4_000)),
    (quantity_milli == 100 && rate_micros == 10_000 ==> result == Some(1_000)),
    (quantity_milli == 100 && rate_micros == 170_000 ==> result == Some(17_000)),
))]
fn checked_cost(quantity_milli: u64, rate_micros: u64) -> Option<u64> {
    let product = quantity_milli.checked_mul(rate_micros)?;
    Some(product.checked_add(999)? / 1000)
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (candidate_cost as int + retrieval_cost as int + minimum_charge as int <= u64::MAX as int),
    result.is_some() ==> result->Some_0 as int ==
        candidate_cost as int + retrieval_cost as int + minimum_charge as int,
    (candidate_cost == 12_000 && retrieval_cost == 0 && minimum_charge == 0 ==> result == Some(12_000)),
    (candidate_cost == 4_000 && retrieval_cost == 1_000 && minimum_charge == 0 ==> result == Some(5_000)),
    (candidate_cost == 4_000 && retrieval_cost == 17_000 && minimum_charge == 0 ==> result == Some(21_000)),
))]
fn checked_total(candidate_cost: u64, retrieval_cost: u64, minimum_charge: u64) -> Option<u64> {
    candidate_cost
        .checked_add(retrieval_cost)?
        .checked_add(minimum_charge)
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (current_cost > alternative_cost),
    result.is_some() ==> result->Some_0 as int == current_cost as int - alternative_cost as int,
))]
fn checked_positive_savings(current_cost: u64, alternative_cost: u64) -> Option<u64> {
    if !flux_core::positive_cost_delta(current_cost, alternative_cost) {
        return None;
    }
    current_cost.checked_sub(alternative_cost)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (match result.economic_effect {
        EconomicEffect::AvoidableSavings { amount_micros, .. } =>
            amount_micros > 0 && !evidence.retention_locked && result.remediation.is_some(),
        EconomicEffect::NoEconomicClaim(_) => result.remediation.is_none(),
    }),
    (evidence.retention_locked ==> result.remediation.is_none()),
    (match result.economic_effect {
        EconomicEffect::AvoidableSavings { amount_micros, .. } =>
            amount_micros as int ==
                ((match evidence.billed_gib_month_milli {
                    Some(value) => value,
                    None => 0u64,
                }) as int
                    * (match evidence.current_rate_micros_per_gib_month {
                    Some(value) => value,
                    None => 0u64,
                }) as int + 999) / 1000
                - (((match evidence.billed_gib_month_milli {
                    Some(value) => value,
                    None => 0u64,
                }) as int
                    * (match evidence.candidate_rate_micros_per_gib_month {
                    Some(value) => value,
                    None => 0u64,
                }) as int + 999) / 1000
                    + if (match evidence.retrieval_volume_milligi_b {
                    Some(value) => value,
                    None => 0u64,
                }) == 0 { 0 } else {
                        ((match evidence.retrieval_volume_milligi_b {
                    Some(value) => value,
                    None => 0u64,
                }) as int
                            * (match evidence.retrieval_rate_micros_per_gib {
                    Some(value) => value,
                    None => 0u64,
                }) as int + 999) / 1000
                    }
                    + (match evidence.remaining_minimum_charge_micros {
                    Some(value) => value,
                    None => 0u64,
                }) as int),
        EconomicEffect::NoEconomicClaim(_) => true,
    }),
    (!evidence.scope_complete
        ==> !matches!(result.economic_effect, EconomicEffect::AvoidableSavings { .. })),
    (evidence.object_age_days.is_none()
        ==> !matches!(result.economic_effect, EconomicEffect::AvoidableSavings { .. })),
    (evidence.access_log_days_complete.is_none()
        ==> !matches!(result.economic_effect, EconomicEffect::AvoidableSavings { .. })),
    (evidence.accesses_in_window.is_none()
        ==> !matches!(result.economic_effect, EconomicEffect::AvoidableSavings { .. })),
    (evidence.retrieval_log_days_complete.is_none()
        ==> !matches!(result.economic_effect, EconomicEffect::AvoidableSavings { .. })),
    ((match evidence.access_log_days_complete {
        Some(value) => value,
        None => 90u8,
    }) < 90u8
        ==> !matches!(result.economic_effect, EconomicEffect::AvoidableSavings { .. })),
    ((match evidence.retrieval_log_days_complete {
        Some(value) => value,
        None => 90u8,
    }) < 90u8
        ==> !matches!(result.economic_effect, EconomicEffect::AvoidableSavings { .. })),
    ((!evidence.scope_complete
        || evidence.object_age_days.is_none()
        || evidence.access_log_days_complete.is_none()
        || (match evidence.access_log_days_complete {
        Some(value) => value,
        None => 90u8,
    }) < 90u8
        || evidence.accesses_in_window.is_none()
        || evidence.retrieval_log_days_complete.is_none()
        || (match evidence.retrieval_log_days_complete {
        Some(value) => value,
        None => 90u8,
    }) < 90u8
        || evidence.billed_gib_month_milli.is_none()
        || evidence.current_rate_micros_per_gib_month.is_none()
        || evidence.candidate_rate_micros_per_gib_month.is_none()
        || evidence.retrieval_volume_milligi_b.is_none()
        || (evidence.retrieval_volume_milligi_b != Some(0u64)
            && evidence.retrieval_rate_micros_per_gib.is_none())
        || evidence.remaining_minimum_charge_micros.is_none())
        ==> result.economic_effect == EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoVerifiedOpportunity)
            && result.remediation.is_none()),
    (evidence.storage_class == StorageClass::StandardIa
        && evidence.scope_complete
        && evidence.object_age_days == Some(30u32)
        && evidence.access_log_days_complete == Some(90u8)
        && evidence.accesses_in_window == Some(0u64)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(0u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(12_000u64)
        && evidence.retrieval_rate_micros_per_gib == Some(10_000u64)
        && evidence.minimum_duration_days == Some(30u32)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        && !evidence.retention_locked
        ==> result == CheckResult {
            id: CheckId::ColdIaObjects,
            disposition: Disposition::Finding { class: FindingClass::Waste },
            economic_effect: EconomicEffect::AvoidableSavings {
                amount_micros: 8_000u64,
                quote_source: QuoteSource::SyntheticFixture,
            },
            remediation: Some(Remediation::CompareStandardIa),
        }),
    (evidence.storage_class == StorageClass::StandardIa
        && evidence.scope_complete
        && evidence.object_age_days == Some(30u32)
        && evidence.access_log_days_complete == Some(90u8)
        && evidence.accesses_in_window == Some(0u64)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(0u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(12_000u64)
        && evidence.retrieval_rate_micros_per_gib == Some(10_000u64)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        && evidence.retention_locked
        ==> result == (CheckResult {
            id: CheckId::ColdIaObjects,
            disposition: Disposition::Finding { class: FindingClass::Waste },
            economic_effect: EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
            remediation: None,
        })),
    (evidence.storage_class == StorageClass::StandardIa
        && evidence.scope_complete
        && evidence.object_age_days == Some(30u32)
        && evidence.access_log_days_complete == Some(90u8)
        && evidence.accesses_in_window == Some(1u64)
        ==> result.disposition == Disposition::NoFinding(NoFindingReason::PredicateFalse)
            && result.economic_effect == EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
            && result.remediation.is_none()),
    (evidence.storage_class == StorageClass::StandardIa
        && evidence.scope_complete
        && evidence.object_age_days == Some(30u32)
        && evidence.access_log_days_complete == Some(89u8)
        ==> result.disposition == Disposition::NotAssessed(NotAssessedReason::IncompleteAccessLogs {
            required_days: 90u8,
            complete_days: 89u8,
        })
            && result.economic_effect == EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)),
    (evidence.storage_class == StorageClass::StandardIa
        && evidence.scope_complete
        && evidence.object_age_days == Some(30u32)
        && evidence.access_log_days_complete == Some(90u8)
        && evidence.accesses_in_window == Some(0u64)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(0u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(12_000u64)
        && evidence.retrieval_rate_micros_per_gib.is_none()
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        && !evidence.retention_locked
        ==> result.disposition == Disposition::Finding { class: FindingClass::Waste }
            && result.economic_effect == EconomicEffect::AvoidableSavings {
                amount_micros: 8_000u64,
                quote_source: QuoteSource::SyntheticFixture,
            }),
))]
fn assess_cold_ia(evidence: ObjectEvidence) -> CheckResult {
    let id = CheckId::ColdIaObjects;
    if !matches!(
        evidence.storage_class,
        StorageClass::StandardIa | StorageClass::OneZoneIa
    ) {
        return result(
            id,
            Disposition::NoFinding(NoFindingReason::NotEligible),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    }
    if !evidence.scope_complete {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingDependencyScope),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    }
    let Some(age) = evidence.object_age_days else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingObjectAge),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    if age < 30 {
        return result(
            id,
            Disposition::NoFinding(NoFindingReason::PredicateFalse),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    }
    let Some(days) = evidence.access_log_days_complete else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingAccessLogs),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    if days < 90 {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::IncompleteAccessLogs {
                required_days: 90,
                complete_days: days,
            }),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    }
    let Some(accesses) = evidence.accesses_in_window else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingAccessCount),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    if !flux_core::cold_ia_predicate(age, days, accesses) {
        return result(
            id,
            Disposition::NoFinding(NoFindingReason::PredicateFalse),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    }
    let Some(retrieval_days) = evidence.retrieval_log_days_complete else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingRetrievalLogs),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    if retrieval_days < 90 {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::IncompleteRetrievalLogs {
                required_days: 90,
                complete_days: retrieval_days,
            }),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    }
    let Some(retrieval_volume) = evidence.retrieval_volume_milligi_b else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingRetrievalVolume),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let Some(minimum_charge) = evidence.remaining_minimum_charge_micros else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingMinimumDurationQuote),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let Some(quantity) = evidence.billed_gib_month_milli else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingBilledQuantity),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let Some(current_rate) = evidence.current_rate_micros_per_gib_month else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingCurrentPriceQuote),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let Some(candidate_rate) = evidence.candidate_rate_micros_per_gib_month else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingCandidatePriceQuote),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let Some(current_cost) = checked_cost(quantity, current_rate) else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let Some(candidate_cost) = checked_cost(quantity, candidate_rate) else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let retrieval_cost = if retrieval_volume == 0 {
        0
    } else {
        let Some(retrieval_rate) = evidence.retrieval_rate_micros_per_gib else {
            return result(
                id,
                Disposition::NotAssessed(NotAssessedReason::MissingRetrievalRate),
                no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                None,
            );
        };
        let Some(cost) = checked_cost(retrieval_volume, retrieval_rate) else {
            return result(
                id,
                Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                None,
            );
        };
        cost
    };
    let Some(alternative_cost) = checked_total(candidate_cost, retrieval_cost, minimum_charge)
    else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    if !flux_core::positive_cost_delta(current_cost, alternative_cost) {
        return result(
            id,
            Disposition::NoFinding(NoFindingReason::NoPositiveSavings),
            no_claim(NoEconomicClaimReason::NoPositiveSavings),
            None,
        );
    }
    let Some(savings) = checked_positive_savings(current_cost, alternative_cost) else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(savings as int == current_cost as int - alternative_cost as int);
    }
    if evidence.retention_locked {
        return result(
            id,
            Disposition::Finding {
                class: FindingClass::Waste,
            },
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    }
    result(
        id,
        Disposition::Finding {
            class: FindingClass::Waste,
        },
        EconomicEffect::AvoidableSavings {
            amount_micros: savings,
            quote_source: QuoteSource::SyntheticFixture,
        },
        Some(Remediation::CompareStandardIa),
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (match result.economic_effect {
        EconomicEffect::AvoidableSavings { amount_micros, .. } =>
            amount_micros > 0 && !evidence.retention_locked && result.remediation.is_some(),
        EconomicEffect::NoEconomicClaim(_) => result.remediation.is_none(),
    }),
    (evidence.retention_locked ==> result.remediation.is_none()),
    (match result.economic_effect {
        EconomicEffect::AvoidableSavings { amount_micros, .. } =>
            amount_micros as int ==
                ((match evidence.billed_gib_month_milli {
                    Some(value) => value,
                    None => 0u64,
                }) as int
                    * (match evidence.current_rate_micros_per_gib_month {
                    Some(value) => value,
                    None => 0u64,
                }) as int + 999) / 1000
                - (((match evidence.billed_gib_month_milli {
                    Some(value) => value,
                    None => 0u64,
                }) as int
                    * (match evidence.candidate_rate_micros_per_gib_month {
                    Some(value) => value,
                    None => 0u64,
                }) as int + 999) / 1000
                    + if (match evidence.retrieval_volume_milligi_b {
                    Some(value) => value,
                    None => 0u64,
                }) == 0 { 0 } else {
                        ((match evidence.retrieval_volume_milligi_b {
                    Some(value) => value,
                    None => 0u64,
                }) as int
                            * (match evidence.retrieval_rate_micros_per_gib {
                    Some(value) => value,
                    None => 0u64,
                }) as int + 999) / 1000
                    }
                    + (match evidence.remaining_minimum_charge_micros {
                    Some(value) => value,
                    None => 0u64,
                }) as int),
        EconomicEffect::NoEconomicClaim(_) => true,
    }),
    (!evidence.scope_complete
        ==> !matches!(result.economic_effect, EconomicEffect::AvoidableSavings { .. })),
    (evidence.object_age_days.is_none()
        ==> !matches!(result.economic_effect, EconomicEffect::AvoidableSavings { .. })),
    (evidence.minimum_duration_days.is_none()
        ==> !matches!(result.economic_effect, EconomicEffect::AvoidableSavings { .. })),
    (evidence.retrieval_log_days_complete.is_none()
        ==> !matches!(result.economic_effect, EconomicEffect::AvoidableSavings { .. })),
    ((match evidence.retrieval_log_days_complete {
        Some(value) => value,
        None => 90u8,
    }) < 90u8
        ==> !matches!(result.economic_effect, EconomicEffect::AvoidableSavings { .. })),
    ((!evidence.scope_complete
        || evidence.object_age_days.is_none()
        || evidence.minimum_duration_days.is_none()
        || evidence.retrieval_log_days_complete.is_none()
        || (match evidence.retrieval_log_days_complete {
        Some(value) => value,
        None => 90u8,
    }) < 90u8
        || evidence.billed_gib_month_milli.is_none()
        || evidence.retrieval_volume_milligi_b.is_none()
        || evidence.retrieval_rate_micros_per_gib.is_none()
        || evidence.remaining_minimum_charge_micros.is_none()
        || evidence.current_rate_micros_per_gib_month.is_none()
        || evidence.candidate_rate_micros_per_gib_month.is_none())
        ==> result.economic_effect == EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoVerifiedOpportunity)
            && result.remediation.is_none()),
    (evidence.storage_class == StorageClass::DeepArchive
        && evidence.scope_complete
        && evidence.object_age_days == Some(91u32)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(100u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(4_000u64)
        && evidence.retrieval_rate_micros_per_gib == Some(10_000u64)
        && evidence.minimum_duration_days == Some(90u32)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        && !evidence.retention_locked
        ==> result == CheckResult {
            id: CheckId::ArchiveRetrievalBreakeven,
            disposition: Disposition::Finding { class: FindingClass::Waste },
            economic_effect: EconomicEffect::AvoidableSavings {
                amount_micros: 15_000u64,
                quote_source: QuoteSource::SyntheticFixture,
            },
            remediation: Some(Remediation::CompareArchiveAndRestore),
        }),
    (evidence.storage_class == StorageClass::DeepArchive
        && evidence.scope_complete
        && evidence.object_age_days == Some(91u32)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(100u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(4_000u64)
        && evidence.retrieval_rate_micros_per_gib == Some(10_000u64)
        && evidence.minimum_duration_days == Some(90u32)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        && evidence.retention_locked
        ==> result == (CheckResult {
            id: CheckId::ArchiveRetrievalBreakeven,
            disposition: Disposition::Finding { class: FindingClass::Waste },
            economic_effect: EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
            remediation: None,
        })),
    (evidence.storage_class == StorageClass::DeepArchive
        && evidence.scope_complete
        && evidence.object_age_days == Some(91u32)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(100u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(4_000u64)
        && evidence.retrieval_rate_micros_per_gib == Some(170_000u64)
        && evidence.minimum_duration_days == Some(90u32)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        ==> result.disposition == Disposition::NoFinding(NoFindingReason::NoPositiveSavings)
            && result.economic_effect == EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoPositiveSavings)
            && result.remediation.is_none()),
    (evidence.storage_class == StorageClass::DeepArchive
        && evidence.scope_complete
        && evidence.object_age_days == Some(91u32)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(100u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(4_000u64)
        && evidence.retrieval_rate_micros_per_gib == Some(170_000u64)
        && evidence.minimum_duration_days == Some(90u32)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        ==> result.disposition == Disposition::NoFinding(NoFindingReason::NoPositiveSavings)
            && result.economic_effect == EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoPositiveSavings)
            && result.remediation.is_none()),
    (evidence.storage_class == StorageClass::DeepArchive
        && evidence.scope_complete
        && evidence.object_age_days == Some(90u32)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(100u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(4_000u64)
        && evidence.retrieval_rate_micros_per_gib == Some(10_000u64)
        && evidence.minimum_duration_days == Some(90u32)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        && !evidence.retention_locked
        ==> result.disposition == Disposition::Finding { class: FindingClass::Waste }),
    (evidence.storage_class == StorageClass::DeepArchive
        && evidence.scope_complete
        && evidence.object_age_days == Some(89u32)
        && evidence.minimum_duration_days == Some(90u32)
        ==> result.disposition == Disposition::NoFinding(NoFindingReason::PredicateFalse)),
    (evidence.storage_class == StorageClass::DeepArchive
        && evidence.scope_complete
        && evidence.object_age_days == Some(91u32)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(100u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(4_000u64)
        && evidence.retrieval_rate_micros_per_gib.is_none()
        && evidence.minimum_duration_days == Some(90u32)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        ==> result == CheckResult {
            id: CheckId::ArchiveRetrievalBreakeven,
            disposition: Disposition::NotAssessed(NotAssessedReason::MissingRetrievalRate),
            economic_effect: EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
            remediation: None,
        }),
))]
fn assess_archive(evidence: ObjectEvidence) -> CheckResult {
    let id = CheckId::ArchiveRetrievalBreakeven;
    if !matches!(
        evidence.storage_class,
        StorageClass::GlacierFlexibleRetrieval | StorageClass::DeepArchive
    ) {
        return result(
            id,
            Disposition::NoFinding(NoFindingReason::NotEligible),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    }
    if !evidence.scope_complete {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingDependencyScope),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    }
    let Some(age) = evidence.object_age_days else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingObjectAge),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let Some(minimum_days) = evidence.minimum_duration_days else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingMinimumDuration),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    if !flux_core::archive_age_predicate(age, minimum_days) {
        return result(
            id,
            Disposition::NoFinding(NoFindingReason::PredicateFalse),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    }
    let Some(days) = evidence.retrieval_log_days_complete else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingRetrievalLogs),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    if days < 90 {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::IncompleteRetrievalLogs {
                required_days: 90,
                complete_days: days,
            }),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    }
    let Some(quantity) = evidence.billed_gib_month_milli else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingBilledQuantity),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let Some(retrieval_volume) = evidence.retrieval_volume_milligi_b else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingRetrievalVolume),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let Some(retrieval_rate) = evidence.retrieval_rate_micros_per_gib else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingRetrievalRate),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let Some(minimum_charge) = evidence.remaining_minimum_charge_micros else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingMinimumDurationQuote),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let Some(current_rate) = evidence.current_rate_micros_per_gib_month else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingCurrentPriceQuote),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let Some(archive_rate) = evidence.candidate_rate_micros_per_gib_month else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::MissingCandidatePriceQuote),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let (Some(current_cost), Some(archive_cost), Some(retrieval_cost)) = (
        checked_cost(quantity, current_rate),
        checked_cost(quantity, archive_rate),
        checked_cost(retrieval_volume, retrieval_rate),
    ) else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    let Some(alternative_cost) = checked_total(archive_cost, retrieval_cost, minimum_charge) else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    if !flux_core::positive_cost_delta(current_cost, alternative_cost) {
        return result(
            id,
            Disposition::NoFinding(NoFindingReason::NoPositiveSavings),
            no_claim(NoEconomicClaimReason::NoPositiveSavings),
            None,
        );
    }
    let Some(savings) = checked_positive_savings(current_cost, alternative_cost) else {
        return result(
            id,
            Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(savings as int == current_cost as int - alternative_cost as int);
    }
    if evidence.retention_locked {
        return result(
            id,
            Disposition::Finding {
                class: FindingClass::Waste,
            },
            no_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            None,
        );
    }
    result(
        id,
        Disposition::Finding {
            class: FindingClass::Waste,
        },
        EconomicEffect::AvoidableSavings {
            amount_micros: savings,
            quote_source: QuoteSource::SyntheticFixture,
        },
        Some(Remediation::CompareArchiveAndRestore),
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (match result.economic_effect {
        EconomicEffect::AvoidableSavings { amount_micros, .. } =>
            amount_micros > 0 && !evidence.retention_locked && result.remediation.is_some(),
        EconomicEffect::NoEconomicClaim(_) => result.remediation.is_none(),
    }),
    (check == CheckId::ColdIaObjects
        && (!evidence.scope_complete
            || evidence.object_age_days.is_none()
            || evidence.access_log_days_complete.is_none()
            || (match evidence.access_log_days_complete {
        Some(value) => value,
        None => 90u8,
    }) < 90u8
            || evidence.accesses_in_window.is_none()
            || evidence.retrieval_log_days_complete.is_none()
            || (match evidence.retrieval_log_days_complete {
        Some(value) => value,
        None => 90u8,
    }) < 90u8
            || evidence.billed_gib_month_milli.is_none()
            || evidence.current_rate_micros_per_gib_month.is_none()
            || evidence.candidate_rate_micros_per_gib_month.is_none()
            || evidence.retrieval_volume_milligi_b.is_none()
            || (evidence.retrieval_volume_milligi_b != Some(0u64)
                && evidence.retrieval_rate_micros_per_gib.is_none())
            || evidence.remaining_minimum_charge_micros.is_none())
        ==> result.economic_effect == EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoVerifiedOpportunity)
            && result.remediation.is_none()),
    (check == CheckId::ArchiveRetrievalBreakeven
        && (!evidence.scope_complete
            || evidence.object_age_days.is_none()
            || evidence.minimum_duration_days.is_none()
            || evidence.retrieval_log_days_complete.is_none()
            || (match evidence.retrieval_log_days_complete {
        Some(value) => value,
        None => 90u8,
    }) < 90u8
            || evidence.billed_gib_month_milli.is_none()
            || evidence.retrieval_volume_milligi_b.is_none()
            || evidence.retrieval_rate_micros_per_gib.is_none()
            || evidence.current_rate_micros_per_gib_month.is_none()
            || evidence.candidate_rate_micros_per_gib_month.is_none()
            || evidence.remaining_minimum_charge_micros.is_none())
        ==> result.economic_effect == EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoVerifiedOpportunity)
            && result.remediation.is_none()),
    (check == CheckId::ColdIaObjects
        && evidence.storage_class == StorageClass::StandardIa
        && evidence.scope_complete
        && evidence.object_age_days == Some(30u32)
        && evidence.access_log_days_complete == Some(90u8)
        && evidence.accesses_in_window == Some(0u64)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(0u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(12_000u64)
        && evidence.retrieval_rate_micros_per_gib == Some(10_000u64)
        && evidence.minimum_duration_days == Some(30u32)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        && !evidence.retention_locked
        ==> result.disposition == Disposition::Finding { class: FindingClass::Waste }
            && result.economic_effect == EconomicEffect::AvoidableSavings {
                amount_micros: 8_000u64,
                quote_source: QuoteSource::SyntheticFixture,
            }
            && result.remediation == Some(Remediation::CompareStandardIa)),
    (check == CheckId::ArchiveRetrievalBreakeven
        && evidence.storage_class == StorageClass::DeepArchive
        && evidence.scope_complete
        && evidence.object_age_days == Some(91u32)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(100u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(4_000u64)
        && evidence.retrieval_rate_micros_per_gib == Some(10_000u64)
        && evidence.minimum_duration_days == Some(90u32)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        && !evidence.retention_locked
        ==> result.disposition == Disposition::Finding { class: FindingClass::Waste }
            && result.economic_effect == EconomicEffect::AvoidableSavings {
                amount_micros: 15_000u64,
                quote_source: QuoteSource::SyntheticFixture,
            }
            && result.remediation == Some(Remediation::CompareArchiveAndRestore)),
    (check == CheckId::ColdIaObjects
        && evidence.storage_class == StorageClass::StandardIa
        && evidence.scope_complete
        && evidence.object_age_days == Some(30u32)
        && evidence.access_log_days_complete == Some(90u8)
        && evidence.accesses_in_window == Some(0u64)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(0u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(12_000u64)
        && evidence.retrieval_rate_micros_per_gib == Some(10_000u64)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        && evidence.retention_locked
        ==> result == CheckResult {
            id: CheckId::ColdIaObjects,
            disposition: Disposition::Finding { class: FindingClass::Waste },
            economic_effect: EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
            remediation: None,
        }),
    (check == CheckId::ColdIaObjects
        && evidence.storage_class == StorageClass::StandardIa
        && evidence.scope_complete
        && evidence.object_age_days == Some(30u32)
        && evidence.access_log_days_complete == Some(90u8)
        && evidence.accesses_in_window == Some(1u64)
        ==> result.disposition == Disposition::NoFinding(NoFindingReason::PredicateFalse)
            && result.economic_effect == EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
            && result.remediation.is_none()),
    (check == CheckId::ColdIaObjects
        && evidence.storage_class == StorageClass::StandardIa
        && evidence.scope_complete
        && evidence.object_age_days == Some(30u32)
        && evidence.access_log_days_complete == Some(89u8)
        ==> result.disposition == Disposition::NotAssessed(NotAssessedReason::IncompleteAccessLogs {
            required_days: 90u8,
            complete_days: 89u8,
        })
            && result.economic_effect == EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)),
    (check == CheckId::ColdIaObjects
        && evidence.storage_class == StorageClass::StandardIa
        && evidence.scope_complete
        && evidence.object_age_days == Some(30u32)
        && evidence.access_log_days_complete == Some(90u8)
        && evidence.accesses_in_window == Some(0u64)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(0u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(12_000u64)
        && evidence.retrieval_rate_micros_per_gib.is_none()
        && evidence.minimum_duration_days == Some(30u32)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        && !evidence.retention_locked
        ==> result.disposition == Disposition::Finding { class: FindingClass::Waste }
            && result.economic_effect == EconomicEffect::AvoidableSavings {
                amount_micros: 8_000u64,
                quote_source: QuoteSource::SyntheticFixture,
            }),
    (check == CheckId::ArchiveRetrievalBreakeven
        && evidence.storage_class == StorageClass::DeepArchive
        && evidence.scope_complete
        && evidence.object_age_days == Some(91u32)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(100u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(4_000u64)
        && evidence.retrieval_rate_micros_per_gib == Some(170_000u64)
        && evidence.minimum_duration_days == Some(90u32)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        ==> result.disposition == Disposition::NoFinding(NoFindingReason::NoPositiveSavings)
            && result.economic_effect == EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoPositiveSavings)
            && result.remediation.is_none()),
    (check == CheckId::ArchiveRetrievalBreakeven
        && evidence.storage_class == StorageClass::DeepArchive
        && evidence.scope_complete
        && evidence.object_age_days == Some(91u32)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(100u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(4_000u64)
        && evidence.retrieval_rate_micros_per_gib.is_none()
        && evidence.minimum_duration_days == Some(90u32)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        ==> result == CheckResult {
            id: CheckId::ArchiveRetrievalBreakeven,
            disposition: Disposition::NotAssessed(NotAssessedReason::MissingRetrievalRate),
            economic_effect: EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
            remediation: None,
        }),
    (check == CheckId::ArchiveRetrievalBreakeven
        && evidence.storage_class == StorageClass::DeepArchive
        && evidence.scope_complete
        && evidence.object_age_days == Some(90u32)
        && evidence.retrieval_log_days_complete == Some(90u8)
        && evidence.retrieval_volume_milligi_b == Some(100u64)
        && evidence.billed_gib_month_milli == Some(1000u64)
        && evidence.current_rate_micros_per_gib_month == Some(20_000u64)
        && evidence.candidate_rate_micros_per_gib_month == Some(4_000u64)
        && evidence.retrieval_rate_micros_per_gib == Some(10_000u64)
        && evidence.minimum_duration_days == Some(90u32)
        && evidence.remaining_minimum_charge_micros == Some(0u64)
        && !evidence.retention_locked
        ==> result.disposition == Disposition::Finding { class: FindingClass::Waste }),
    (check == CheckId::ArchiveRetrievalBreakeven
        && evidence.storage_class == StorageClass::DeepArchive
        && evidence.scope_complete
        && evidence.object_age_days == Some(89u32)
        && evidence.minimum_duration_days == Some(90u32)
        ==> result.disposition == Disposition::NoFinding(NoFindingReason::PredicateFalse)),
))]
#[must_use]
pub fn evaluate_check(check: CheckId, evidence: ObjectEvidence) -> CheckResult {
    match check {
        CheckId::ColdIaObjects => assess_cold_ia(evidence),
        CheckId::ArchiveRetrievalBreakeven => assess_archive(evidence),
    }
}

#[cfg(not(inventory_verus))]
pub mod consumer;

#[cfg(not(inventory_verus))]
pub use consumer::{
    EvaluationError, PricingEvidenceStatus, ProjectionError, SavingsLine, SavingsPublication,
    Ws304IntakeError, Ws304Item, Ws304ReportProjection, evaluate_ws304, project_ws304_report,
    project_ws304_savings, publish_ws304_savings, record_ws304_findings,
};

#[cfg(all(test, not(inventory_verus)))]
mod tests;
