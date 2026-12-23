use super::flux_core::{
    analytics_exports_assessment, complete_90d, inventory_destination_assessment,
};
use super::{CheckId, Classification, NoFindingReason, NotAssessedReason};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetentionStatus {
    Unknown,
    Active,
    Inactive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryDestinationEvidence<'a> {
    pub subject: Option<&'a [u8]>,
    pub object_count: Option<u64>,
    pub active_inventory_config: Option<bool>,
    pub listing_complete: bool,
    pub lookback_days: i128,
    pub retention: RetentionStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnalyticsExportEvidence<'a> {
    pub subject: Option<&'a [u8]>,
    pub exports_generated: Option<u64>,
    pub consumer_reads: Option<u64>,
    pub access_logs_complete: bool,
    pub lookback_days: i128,
    pub retention: RetentionStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence<'a> {
    InventoryDestination(InventoryDestinationEvidence<'a>),
    AnalyticsExport(AnalyticsExportEvidence<'a>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicClaimReason {
    HygieneOnly,
    NoVerifiedOpportunity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    NoEconomicClaim(NoEconomicClaimReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub classification: Classification,
    pub economic_effect: EconomicEffect,
}

pub fn assess(check: CheckId, evidence: Evidence<'_>, _observed_at_ms: u64) -> Assessment {
    let classification = match (check, evidence) {
        (CheckId::EmptyInventoryDestination, Evidence::InventoryDestination(evidence)) => {
            assess_inventory_destination(evidence)
        }
        (CheckId::UnconsumedAnalyticsExports, Evidence::AnalyticsExport(evidence)) => {
            assess_analytics_exports(evidence)
        }
        _ => Classification::NotEligible,
    };
    Assessment {
        classification,
        economic_effect: match classification {
            Classification::Finding => {
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
            }
            _ => EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
        },
    }
}

fn assess_inventory_destination(evidence: InventoryDestinationEvidence<'_>) -> Classification {
    let retention = match evidence.retention {
        RetentionStatus::Unknown => None,
        RetentionStatus::Active => Some(false),
        RetentionStatus::Inactive => Some(true),
    };
    match inventory_destination_assessment(
        evidence.listing_complete,
        evidence.lookback_days,
        evidence.object_count,
        evidence.active_inventory_config,
        retention,
    ) {
        Some(true) => Classification::Finding,
        Some(false) => {
            if evidence.active_inventory_config == Some(true)
                || evidence.object_count != Some(0)
                || evidence.retention == RetentionStatus::Active
            {
                Classification::NoFinding(NoFindingReason::ActiveCounterexample)
            } else {
                Classification::NoFinding(NoFindingReason::PredicateFalse)
            }
        }
        None => Classification::NotAssessed(inventory_not_assessed_reason(&evidence)),
    }
}

fn inventory_not_assessed_reason(evidence: &InventoryDestinationEvidence<'_>) -> NotAssessedReason {
    if !evidence.listing_complete {
        NotAssessedReason::IncompleteListing
    } else if !complete_90d(evidence.lookback_days) {
        NotAssessedReason::InvalidLookback
    } else if evidence.object_count.is_none() {
        NotAssessedReason::MissingObjectCount
    } else if evidence.active_inventory_config.is_none() {
        NotAssessedReason::MissingInventoryConfig
    } else {
        NotAssessedReason::MissingRetentionStatus
    }
}

fn assess_analytics_exports(evidence: AnalyticsExportEvidence<'_>) -> Classification {
    let retention = match evidence.retention {
        RetentionStatus::Unknown => None,
        RetentionStatus::Active => Some(false),
        RetentionStatus::Inactive => Some(true),
    };
    match analytics_exports_assessment(
        evidence.access_logs_complete,
        evidence.lookback_days,
        evidence.exports_generated,
        evidence.consumer_reads,
        retention,
    ) {
        Some(true) => Classification::Finding,
        Some(false) => {
            if evidence.consumer_reads != Some(0) || evidence.retention == RetentionStatus::Active {
                Classification::NoFinding(NoFindingReason::ActiveCounterexample)
            } else {
                Classification::NoFinding(NoFindingReason::PredicateFalse)
            }
        }
        None => Classification::NotAssessed(analytics_not_assessed_reason(&evidence)),
    }
}

fn analytics_not_assessed_reason(evidence: &AnalyticsExportEvidence<'_>) -> NotAssessedReason {
    if !evidence.access_logs_complete {
        NotAssessedReason::MissingAccessLogs
    } else if !complete_90d(evidence.lookback_days) {
        NotAssessedReason::InvalidLookback
    } else if evidence.exports_generated.is_none() {
        NotAssessedReason::MissingExportCount
    } else if evidence.consumer_reads.is_none() {
        NotAssessedReason::MissingConsumerReads
    } else {
        NotAssessedReason::MissingRetentionStatus
    }
}
