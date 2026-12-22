#[path = "../../crates/assessment/src/waste/wdynamodb01/decision.rs"]
mod decision;

use decision::{
    BillingMode, CheckId, Classification, DynamoDbEvidence, DynamoDbPolicy, DynamoDbRates,
    NotAssessedReason, ResourceKind,
};

#[cfg_attr(flux, flux::sig(fn(provisioned_table: bool, observations_available: bool, lookback_complete: bool, reads_available: bool, lookback_hours: i128, minimum_lookback_hours: i128, observed_reads: i128, idle_read_threshold: i128) -> bool[provisioned_table && observations_available && lookback_complete && reads_available && lookback_hours >= 0 && minimum_lookback_hours >= 0 && lookback_hours >= minimum_lookback_hours && observed_reads >= 0 && idle_read_threshold >= 0 && observed_reads <= idle_read_threshold]))]
fn idle_table_admission_matches_all_evidence_and_thresholds(
    provisioned_table: bool,
    observations_available: bool,
    lookback_complete: bool,
    reads_available: bool,
    lookback_hours: i128,
    minimum_lookback_hours: i128,
    observed_reads: i128,
    idle_read_threshold: i128,
) -> bool {
    decision::idle_table_candidate_admitted(
        provisioned_table && observations_available && lookback_complete && reads_available,
        lookback_hours,
        minimum_lookback_hours,
        observed_reads,
        idle_read_threshold,
    )
}

#[cfg_attr(flux, flux::sig(fn(provisioned_index: bool, observations_available: bool, lookback_complete: bool, reads_available: bool, table_reads_available: bool, lookback_hours: i128, minimum_lookback_hours: i128, index_reads: i128, table_reads: i128, idle_read_threshold: i128) -> bool[provisioned_index && observations_available && lookback_complete && reads_available && table_reads_available && lookback_hours >= 0 && minimum_lookback_hours >= 0 && lookback_hours >= minimum_lookback_hours && index_reads >= 0 && table_reads >= 0 && idle_read_threshold >= 0 && index_reads <= idle_read_threshold && table_reads != 0]))]
fn unused_index_admission_matches_all_evidence_and_thresholds(
    provisioned_index: bool,
    observations_available: bool,
    lookback_complete: bool,
    reads_available: bool,
    table_reads_available: bool,
    lookback_hours: i128,
    minimum_lookback_hours: i128,
    index_reads: i128,
    table_reads: i128,
    idle_read_threshold: i128,
) -> bool {
    decision::unused_index_candidate_admitted(
        provisioned_index
            && observations_available
            && lookback_complete
            && reads_available
            && table_reads_available,
        lookback_hours,
        minimum_lookback_hours,
        index_reads,
        table_reads,
        idle_read_threshold,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn idle_table_accepts_exact_complete_zero_read_boundary() -> bool {
    decision::idle_table_candidate_admitted(true, 336, 336, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn idle_table_rejects_one_read_above_threshold() -> bool {
    decision::idle_table_candidate_admitted(true, 336, 336, 1, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn idle_table_missing_lookback_evidence_is_not_admitted() -> bool {
    decision::idle_table_candidate_admitted(false, 336, 336, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn idle_table_rejects_on_demand_resource() -> bool {
    decision::idle_table_candidate_admitted(false, 336, 336, 0, 0)
}
#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn idle_table_rejects_lookback_one_hour_short() -> bool {
    decision::idle_table_candidate_admitted(true, 335, 336, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn idle_table_rejects_negative_observed_reads() -> bool {
    decision::idle_table_candidate_admitted(true, 336, 336, -1, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn idle_table_rejects_negative_threshold() -> bool {
    decision::idle_table_candidate_admitted(true, 336, 336, 0, -1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn idle_table_rejects_negative_lookback_through_classifier() -> bool {
    decision::classify(
        CheckId::IdleProvisionedTable,
        DynamoDbEvidence {
            resource_kind: ResourceKind::Table,
            billing_mode: BillingMode::ProvisionedOnly,
            observations_available: true,
            lookback_hours: Some(-1),
            observed_read_units: Some(0),
            table_read_units: None,
            age_days: 45,
            read_capacity_unit_hours: Some(100),
            write_capacity_unit_hours: None,
            index_identity: None,
            deployed_resource_digest: Some([1; 32]),
        },
        DynamoDbPolicy::default_policy(),
        DynamoDbRates::unpriced(),
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn idle_table_rejects_negative_observed_reads_through_classifier() -> bool {
    decision::classify(
        CheckId::IdleProvisionedTable,
        DynamoDbEvidence {
            resource_kind: ResourceKind::Table,
            billing_mode: BillingMode::ProvisionedOnly,
            observations_available: true,
            lookback_hours: Some(336),
            observed_read_units: Some(-1),
            table_read_units: None,
            age_days: 45,
            read_capacity_unit_hours: Some(100),
            write_capacity_unit_hours: None,
            index_identity: None,
            deployed_resource_digest: Some([1; 32]),
        },
        DynamoDbPolicy::default_policy(),
        DynamoDbRates::unpriced(),
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unused_index_accepts_exact_boundary_with_active_table() -> bool {
    decision::unused_index_candidate_admitted(true, 336, 336, 0, 1, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unused_index_rejects_one_read_above_threshold() -> bool {
    decision::unused_index_candidate_admitted(true, 336, 336, 1, 1, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unused_index_missing_table_observation_is_not_admitted() -> bool {
    decision::unused_index_candidate_admitted(false, 336, 336, 0, 1, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unused_index_rejects_lookback_one_hour_short() -> bool {
    decision::unused_index_candidate_admitted(true, 335, 336, 0, 1, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unused_index_rejects_negative_index_reads() -> bool {
    decision::unused_index_candidate_admitted(true, 336, 336, -1, 1, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unused_index_rejects_inactive_parent_table() -> bool {
    decision::unused_index_candidate_admitted(true, 336, 336, 0, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unused_index_rejects_negative_table_reads() -> bool {
    decision::unused_index_candidate_admitted(true, 336, 336, 0, -1, 0)
}
