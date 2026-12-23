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
    /// Completeness of the full 90-day inventory-configuration history.
    pub configuration_history_complete: bool,
    /// Number of days covered by the configuration-history evidence.
    pub configuration_history_days: i128,
    /// Whether any inventory configuration was active during that history.
    pub active_inventory_config_in_window: Option<bool>,
    /// Whether an active producer/report destination exists for this prefix.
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
    /// Completeness of registered-consumer inventory for the export scope.
    pub registered_consumer_scope_complete: bool,
    /// Number of days covered by registered-consumer evidence.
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
        evidence.configuration_history_complete
            && complete_90d(evidence.configuration_history_days),
        evidence.active_inventory_config_in_window,
        evidence.active_report_destination,
        retention,
    ) {
        Some(true) => Classification::Finding,
        Some(false) => {
            if evidence.active_inventory_config_in_window == Some(true)
                || evidence.active_report_destination == Some(true)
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
        evidence.registered_consumer_scope_complete
            && complete_90d(evidence.registered_consumer_scope_days),
        evidence.registered_consumers,
        retention,
    ) {
        Some(true) => Classification::Finding,
        Some(false) => {
            if evidence.consumer_reads != Some(0)
                || evidence.registered_consumers != Some(0)
                || evidence.retention == RetentionStatus::Active
            {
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
