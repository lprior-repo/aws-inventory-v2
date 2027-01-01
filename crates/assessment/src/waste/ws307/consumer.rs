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
    pub configuration_history_complete: bool,
    pub configuration_history_days: i128,
    pub active_inventory_config_in_window: Option<bool>,
    pub active_report_destination: Option<bool>,
    pub listing_complete: bool,
    pub lookback_days: i128,
    pub retention: RetentionStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnalyticsExportEvidence<'a> {
    pub subject: Option<&'a [u8]>,
    pub exports_generated: Option<u64>,
    pub consumer_reads: Option<u64>,
    pub registered_consumer_scope_complete: bool,
    pub registered_consumer_scope_days: i128,
    pub registered_consumers: Option<u64>,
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

#[must_use]
pub fn assess(check: CheckId, evidence: Evidence<'_>, _observed_at_ms: u64) -> Assessment {
    let classification = match (check, evidence) {
        (
            CheckId::EmptyInventoryDestination,
            Evidence::InventoryDestination(inventory_destination_evidence),
        ) => assess_inventory_destination(&inventory_destination_evidence),
        (
            CheckId::UnconsumedAnalyticsExports,
            Evidence::AnalyticsExport(analytics_export_evidence),
        ) => assess_analytics_exports(&analytics_export_evidence),
        _ => Classification::NotEligible,
    };
    Assessment {
        classification,
        economic_effect: match classification {
            Classification::Finding => {
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
            }
            Classification::NoFinding(_)
            | Classification::NotAssessed(_)
            | Classification::NotEligible => {
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
            }
        },
    }
}

fn inventory_no_finding_reason(evidence: &InventoryDestinationEvidence<'_>) -> NoFindingReason {
    if evidence.active_inventory_config_in_window == Some(true)
        || evidence.active_report_destination == Some(true)
        || evidence.retention == RetentionStatus::Active
    {
        NoFindingReason::ActiveCounterexample
    } else {
        NoFindingReason::PredicateFalse
    }
}

fn assess_inventory_destination(evidence: &InventoryDestinationEvidence<'_>) -> Classification {
    let retention = match evidence.retention {
        RetentionStatus::Unknown => None,
        RetentionStatus::Active => Some(false),
        RetentionStatus::Inactive => Some(true),
    };
    match inventory_destination_assessment(
        evidence.listing_complete,
        evidence.lookback_days,
        evidence.object_count,
        evidence.configuration_history_complete
            && complete_90d(evidence.configuration_history_days),
        evidence.active_inventory_config_in_window,
        evidence.active_report_destination,
        retention,
    ) {
        Some(true) => Classification::Finding,
        Some(false) => Classification::NoFinding(inventory_no_finding_reason(evidence)),
        None => Classification::NotAssessed(inventory_not_assessed_reason(evidence)),
    }
}

fn inventory_not_assessed_reason(evidence: &InventoryDestinationEvidence<'_>) -> NotAssessedReason {
    if !evidence.listing_complete {
        NotAssessedReason::IncompleteListing
    } else if !complete_90d(evidence.lookback_days) {
        NotAssessedReason::InvalidLookback
    } else if evidence.object_count.is_none() {
        NotAssessedReason::MissingObjectCount
    } else if !evidence.configuration_history_complete || evidence.configuration_history_days != 90
    {
        NotAssessedReason::IncompleteConfigurationHistory
    } else if evidence.active_inventory_config_in_window.is_none() {
        NotAssessedReason::MissingInventoryConfig
    } else if evidence.active_report_destination.is_none() {
        NotAssessedReason::MissingReportDestinationStatus
    } else {
        NotAssessedReason::MissingRetentionStatus
    }
}

fn assess_analytics_exports(evidence: &AnalyticsExportEvidence<'_>) -> Classification {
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
        evidence.registered_consumer_scope_complete
            && complete_90d(evidence.registered_consumer_scope_days),
        evidence.registered_consumers,
        retention,
    ) {
        Some(true) => Classification::Finding,
        Some(false) => Classification::NoFinding(analytics_no_finding_reason(evidence)),
        None => Classification::NotAssessed(analytics_not_assessed_reason(evidence)),
    }
}

fn analytics_no_finding_reason(evidence: &AnalyticsExportEvidence<'_>) -> NoFindingReason {
    if evidence.consumer_reads != Some(0)
        || evidence.registered_consumers != Some(0)
        || evidence.retention == RetentionStatus::Active
    {
        NoFindingReason::ActiveCounterexample
    } else {
        NoFindingReason::PredicateFalse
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
    } else if !evidence.registered_consumer_scope_complete
        || evidence.registered_consumer_scope_days != 90
    {
        NotAssessedReason::IncompleteRegisteredConsumerScope
    } else if evidence.registered_consumers.is_none() {
        NotAssessedReason::MissingRegisteredConsumerCount
    } else {
        NotAssessedReason::MissingRetentionStatus
    }
}
