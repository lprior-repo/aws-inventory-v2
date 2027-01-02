#[cfg(not(inventory_verus))]
use crate::evidence::fact::EvidenceReference;
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView};
#[cfg(not(inventory_verus))]
use crate::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
#[cfg(not(inventory_verus))]
use crate::prices::p02::{PriceIndex, PriceInstant};
#[cfg(not(inventory_verus))]
use crate::prices::quote::{ItemRateQuery, price_item_quantity};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_RECOMMENDATIONS, SavingsInputError, SavingsProjectionError,
    SavingsRecommendationInput, encode_savings_csv,
};
#[cfg(not(inventory_verus))]
use crate::report::redaction::ShareSafeReport;
#[cfg(not(inventory_verus))]
use crate::waste::live_consumer::hash_option_i128;

#[cfg(not(inventory_verus))]
use std::convert::TryFrom;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wcloudwatch02/flux_core.rs"]
mod flux_core;
pub use flux_core::{DEBUG_RETENTION_THRESHOLD_DAYS, DUPLICATE_MIN_DESTINATIONS};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    OldDebugRetention,
    DuplicateIngestion,
}

impl CheckId {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OldDebugRetention => "cloudwatch.old_debug_retention",
            Self::DuplicateIngestion => "cloudwatch.duplicate_ingestion",
        }
    }
}

#[cfg(not(inventory_verus))]
fn finding_rule_id(check: CheckId) -> &'static [u8] {
    match check {
        CheckId::OldDebugRetention => b"aws.cloudwatch.old_debug_retention",
        CheckId::DuplicateIngestion => b"aws.cloudwatch.duplicate_ingestion",
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvironmentTag {
    Debug,
    Production,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebugRetentionStatus {
    Eligible,
    ActiveRetention,
    SecurityOrDebuggingException,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkCoverage {
    Complete,
    Partial,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplicationStatus {
    ConfirmedNotReplicated,
    IntentionallyReplicated,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingEnvironmentTag,
    MissingLastEventCoverage,
    MissingRetainedBytes,
    MissingObservationPeriod,
    MissingSourceLinkage,
    MissingBilledQuantity,
    MissingRate,
    PriceUnavailable,
    InvalidQuantity,
    InvalidRate,
    ArithmeticOverflow,
    ProtectionStateUnknown,
    ProtectedOrExempt,
    DuplicateDestination,
    MissingPrimaryDestination,
    IntentionalReplicationExcluded,
    MissingReplicationEvidence,
    EvidenceBindingMismatch,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    HygieneOnly,
    BelowThreshold { observed: i128, threshold: i128 },
    NotEligible,
    NotAssessed(NotAssessedReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DebugLogEvidence {
    pub supplier_resource_digest: [u8; 32],
    pub supplier_source_digest: [u8; 32],
    pub environment_tag: Option<EnvironmentTag>,
    pub retention_status: DebugRetentionStatus,
    pub last_event_age_days: Option<i128>,
    pub retained_bytes: Option<i128>,
    pub billed_gb_month: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DestinationIngestion {
    pub group_id: i128,
    pub source_fingerprint: i128,
    pub billed: bool,
    pub period_day: i128,
    pub ingested_bytes: i128,
    pub billed_gb_month: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateIngestionEvidence {
    pub supplier_resource_digest: [u8; 32],
    pub supplier_source_digest: [u8; 32],
    pub primary_fingerprint: i128,
    pub primary_group_id: Option<i128>,
    pub link_coverage: LinkCoverage,
    pub replication_status: ReplicationStatus,
    pub observation_period_day: Option<i128>,
    pub destinations: Vec<DestinationIngestion>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloudWatchEvidence {
    DebugLog(DebugLogEvidence),
    Ingestion(DuplicateIngestionEvidence),
}

#[cfg(not(inventory_verus))]
fn cloudwatch_evidence_supplier_matches(
    evidence: &CloudWatchEvidence,
    resource: &inventory_core::inventory::ResourceKey,
    source: &[u8],
) -> bool {
    let source_digest = *blake3::hash(source).as_bytes();
    match evidence {
        CloudWatchEvidence::DebugLog(debug) => {
            debug.supplier_resource_digest == *resource.digest().as_bytes()
                && debug.supplier_source_digest == source_digest
        }
        CloudWatchEvidence::Ingestion(ingestion) => {
            ingestion.supplier_resource_digest == *resource.digest().as_bytes()
                && ingestion.supplier_source_digest == source_digest
        }
    }
}
#[cfg(not(inventory_verus))]
#[must_use]
pub fn cloudwatch_evidence_reference(
    check: CheckId,
    evidence: &CloudWatchEvidence,
    source: &[u8],
) -> EvidenceReference {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory/cloudwatch-evidence/v2\0");
    hasher.update(&[match check {
        CheckId::OldDebugRetention => 0,
        CheckId::DuplicateIngestion => 1,
    }]);
    let Ok(source_len) = u64::try_from(source.len()) else {
        return EvidenceReference::from_bytes(*hasher.finalize().as_bytes());
    };
    hasher.update(&source_len.to_le_bytes());
    hasher.update(source);
    match evidence {
        CloudWatchEvidence::DebugLog(debug) => {
            hasher.update(&[0]);
            hasher.update(&debug.supplier_resource_digest);
            hasher.update(&debug.supplier_source_digest);
            hasher.update(&[match debug.environment_tag {
                None => 0,
                Some(EnvironmentTag::Debug) => 1,
                Some(EnvironmentTag::Production) => 2,
            }]);
            hasher.update(&[match debug.retention_status {
                DebugRetentionStatus::Eligible => 0,
                DebugRetentionStatus::ActiveRetention => 1,
                DebugRetentionStatus::SecurityOrDebuggingException => 2,
                DebugRetentionStatus::Unknown => 3,
            }]);
            hash_option_i128(&mut hasher, debug.last_event_age_days);
            hash_option_i128(&mut hasher, debug.retained_bytes);
            hash_option_i128(&mut hasher, debug.billed_gb_month);
        }
        CloudWatchEvidence::Ingestion(ingestion) => {
            hasher.update(&[1]);
            hasher.update(&ingestion.supplier_resource_digest);
            hasher.update(&ingestion.supplier_source_digest);
            hasher.update(&ingestion.primary_fingerprint.to_le_bytes());
            hash_option_i128(&mut hasher, ingestion.primary_group_id);
            hasher.update(&[match ingestion.link_coverage {
                LinkCoverage::Complete => 0,
                LinkCoverage::Partial => 1,
            }]);
            hasher.update(&[match ingestion.replication_status {
                ReplicationStatus::ConfirmedNotReplicated => 0,
                ReplicationStatus::IntentionallyReplicated => 1,
                ReplicationStatus::Unknown => 2,
            }]);
            hash_option_i128(&mut hasher, ingestion.observation_period_day);
            let Ok(destination_count) = u64::try_from(ingestion.destinations.len()) else {
                return EvidenceReference::from_bytes(*hasher.finalize().as_bytes());
            };
            hasher.update(&destination_count.to_le_bytes());
            for destination in &ingestion.destinations {
                hasher.update(b"destination\0");
                hasher.update(&destination.group_id.to_le_bytes());
                hasher.update(&destination.source_fingerprint.to_le_bytes());
                hasher.update(&[u8::from(destination.billed)]);
                hasher.update(&destination.period_day.to_le_bytes());
                hasher.update(&destination.ingested_bytes.to_le_bytes());
                hash_option_i128(&mut hasher, destination.billed_gb_month);
            }
        }
    }
    EvidenceReference::from_bytes(*hasher.finalize().as_bytes())
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn checked_add_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int + right as int
            && left as int + right as int <= i128::MAX as int
    }

    pub open spec fn matches_candidate_spec(
        d: DestinationIngestion,
        fingerprint: i128,
        period: i128,
    ) -> bool {
        d.billed && d.source_fingerprint == fingerprint && d.period_day == period
    }

    pub open spec fn matches_matching_spec(
        d: DestinationIngestion,
        fingerprint: i128,
        period: i128,
    ) -> bool {
        matches_candidate_spec(d, fingerprint, period) && d.ingested_bytes > 0
    }

    pub open spec fn validate_destination_spec(d: DestinationIngestion) -> Result<(), NotAssessedReason> {
        if d.ingested_bytes < 0 {
            Err(NotAssessedReason::InvalidQuantity)
        } else {
            match d.billed_gb_month {
                None => Err(NotAssessedReason::MissingBilledQuantity),
                Some(gb) if gb < 0 => Err(NotAssessedReason::InvalidQuantity),
                Some(gb) if d.ingested_bytes == 0 && gb > 0 => {
                    Err(NotAssessedReason::InvalidQuantity)
                }
                Some(_) => Ok(()),
            }
        }
    }

    pub open spec fn count_prefix_spec(
        destinations: Seq<DestinationIngestion>,
        end: int,
        fingerprint: i128,
        period: i128,
    ) -> int
        recommends 0 <= end <= destinations.len()
        decreases end as nat
    {
        if end >= 1 {
            let previous = count_prefix_spec(destinations, end - 1, fingerprint, period);
            if matches_matching_spec(destinations[end - 1], fingerprint, period) {
                previous + 1
            } else {
                previous
            }
        } else {
            0
        }
    }

    pub open spec fn primary_prefix_spec(
        destinations: Seq<DestinationIngestion>,
        end: int,
        fingerprint: i128,
        period: i128,
    ) -> Option<i128>
        recommends 0 <= end <= destinations.len()
        decreases end as nat
    {
        if end >= 1 {
            let previous = primary_prefix_spec(destinations, end - 1, fingerprint, period);
            let d = destinations[end - 1];
            if matches_matching_spec(d, fingerprint, period) && previous.is_none() {
                Some(d.group_id)
            } else {
                previous
            }
        } else {
            None
        }
    }

    pub open spec fn duplicate_group_prefix_spec(
        destinations: Seq<DestinationIngestion>,
        end: int,
        fingerprint: i128,
        period: i128,
        group_id: i128,
    ) -> bool
        recommends 0 <= end <= destinations.len()
        decreases end as nat
    {
        if end >= 1 {
            let d = destinations[end - 1];
            duplicate_group_prefix_spec(destinations, end - 1, fingerprint, period, group_id)
                || (d.group_id == group_id && matches_matching_spec(d, fingerprint, period))
        } else {
            false
        }
    }
    pub open spec fn validate_prefix_spec(
        destinations: Seq<DestinationIngestion>,
        end: int,
        fingerprint: i128,
        period: i128,
    ) -> Result<(), NotAssessedReason>
        recommends 0 <= end <= destinations.len()
        decreases end as nat
    {
        if end >= 1 {
            match validate_prefix_spec(destinations, end - 1, fingerprint, period) {
                Err(reason) => Err(reason),
                Ok(()) => {
                    let d = destinations[end - 1];
                    if matches_candidate_spec(d, fingerprint, period) {
                        if matches_matching_spec(d, fingerprint, period)
                            && duplicate_group_prefix_spec(
                                destinations,
                                end - 1,
                                fingerprint,
                                period,
                                d.group_id,
                            )
                        {
                            Err(NotAssessedReason::DuplicateDestination)
                        } else {
                            validate_destination_spec(d)
                        }
                    } else {
                        Ok(())
                    }
                }
            }
        } else {
            Ok(())
        }
    }

    pub open spec fn incremental_prefix_spec(
        destinations: Seq<DestinationIngestion>,
        end: int,
        primary_group: i128,
        fingerprint: i128,
        period: i128,
        initial: i128,
    ) -> Result<i128, NotAssessedReason>
        recommends 0 <= end <= destinations.len()
        decreases end as nat
    {
        if end >= 1 {
            match incremental_prefix_spec(
                destinations,
                end - 1,
                primary_group,
                fingerprint,
                period,
                initial,
            ) {
                Err(reason) => Err(reason),
                Ok(previous) => {
                    let d = destinations[end - 1];
                    if matches_matching_spec(d, fingerprint, period) && d.group_id != primary_group {
                        match d.billed_gb_month {
                            None => Err(NotAssessedReason::MissingBilledQuantity),
                            Some(gb) => {
                                if checked_add_fits(previous, gb) {
                                    Ok((previous as int + gb as int) as i128)
                                } else {
                                    Err(NotAssessedReason::ArithmeticOverflow)
                                }
                            }
                        }
                    } else {
                        Ok(previous)
                    }
                }
            }
        } else {
            Ok(initial)
        }
    }

    pub open spec fn price_incremental_spec(quantity: i128, rate: Option<i128>) -> Classification {
        match rate {
            None => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(r) if r < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(_) if quantity == 0 => Classification::HygieneOnly,
            Some(r) => {
                if flux_core::checked_mul_fits(quantity, r) {
                    Classification::Priced {
                        monthly_savings: (quantity as int * r as int) as i128,
                    }
                } else {
                    Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                }
            }
        }
    }

    pub open spec fn debug_classify_spec(d: DebugLogEvidence, rate: Option<i128>) -> Classification {
        match d.retention_status {
            DebugRetentionStatus::ActiveRetention
            | DebugRetentionStatus::SecurityOrDebuggingException => {
                Classification::NotAssessed(NotAssessedReason::ProtectedOrExempt)
            }
            DebugRetentionStatus::Unknown => {
                Classification::NotAssessed(NotAssessedReason::ProtectionStateUnknown)
            }
            DebugRetentionStatus::Eligible => match d.environment_tag {
            None => Classification::NotAssessed(NotAssessedReason::MissingEnvironmentTag),
            Some(EnvironmentTag::Production) => Classification::NotEligible,
            Some(EnvironmentTag::Debug) => {
                match d.last_event_age_days {
                    None => Classification::NotAssessed(NotAssessedReason::MissingLastEventCoverage),
                    Some(age) if age < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                    Some(age) if age <= DEBUG_RETENTION_THRESHOLD_DAYS => {
                        Classification::BelowThreshold {
                            observed: age,
                            threshold: DEBUG_RETENTION_THRESHOLD_DAYS,
                        }
                    }
                    Some(_) => {
                        match d.retained_bytes {
                            None => Classification::NotAssessed(NotAssessedReason::MissingRetainedBytes),
                            Some(bytes) if bytes < 0 => {
                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                            }
                            Some(bytes) if bytes == 0 => Classification::BelowThreshold {
                                observed: 0,
                                threshold: 1,
                            },
                            Some(_) => {
                                match d.billed_gb_month {
                                    None => Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity),
                                    Some(gb) if gb < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                                    Some(gb) => price_incremental_spec(gb, rate),
                                }
                            }
                        }
                    }
                }
            }
        },
        }
    }

    pub open spec fn duplicate_classify_spec(
        evidence: &DuplicateIngestionEvidence,
        rate: Option<i128>,
    ) -> Classification {
        match evidence.replication_status {
            ReplicationStatus::IntentionallyReplicated => {
                Classification::NotAssessed(NotAssessedReason::IntentionalReplicationExcluded)
            }
            ReplicationStatus::Unknown => {
                Classification::NotAssessed(NotAssessedReason::MissingReplicationEvidence)
            }
            ReplicationStatus::ConfirmedNotReplicated => {
                match evidence.observation_period_day {
                    None => Classification::NotAssessed(NotAssessedReason::MissingObservationPeriod),
                    Some(period) if period < 0 => {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    }
                    Some(period) => {
                        match evidence.link_coverage {
                            LinkCoverage::Partial => {
                                Classification::NotAssessed(NotAssessedReason::MissingSourceLinkage)
                            }
                            LinkCoverage::Complete => {
                                let destinations = evidence.destinations@;
                                match validate_prefix_spec(
                                    destinations,
                                    destinations.len() as int,
                                    evidence.primary_fingerprint,
                                    period,
                                ) {
                                    Err(reason) => Classification::NotAssessed(reason),
                                    Ok(()) => {
                                        let count = count_prefix_spec(
                                            destinations,
                                            destinations.len() as int,
                                            evidence.primary_fingerprint,
                                            period,
                                        );
                                        if count < DUPLICATE_MIN_DESTINATIONS as int {
                                            Classification::BelowThreshold {
                                                observed: count as i128,
                                                threshold: DUPLICATE_MIN_DESTINATIONS as i128,
                                            }
                                        } else {
                                            match evidence.primary_group_id {
                                                None => Classification::NotAssessed(
                                                    NotAssessedReason::MissingPrimaryDestination,
                                                ),
                                                Some(primary_group)
                                                    if !duplicate_group_prefix_spec(
                                                        destinations,
                                                        destinations.len() as int,
                                                        evidence.primary_fingerprint,
                                                        period,
                                                        primary_group,
                                                    ) => Classification::NotAssessed(
                                                        NotAssessedReason::MissingPrimaryDestination,
                                                    ),
                                                Some(primary_group) => {
                                                    match incremental_prefix_spec(
                                                        destinations,
                                                        destinations.len() as int,
                                                        primary_group,
                                                        evidence.primary_fingerprint,
                                                        period,
                                                        0,
                                                    ) {
                                                        Err(reason) => {
                                                            Classification::NotAssessed(reason)
                                                        }
                                                        Ok(quantity) => {
                                                            price_incremental_spec(quantity, rate)
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub open spec fn classify_spec(
        check: CheckId,
        evidence: &CloudWatchEvidence,
        rate: Option<i128>,
    ) -> Classification {
        match (check, evidence) {
            (CheckId::OldDebugRetention, CloudWatchEvidence::DebugLog(d)) => {
                debug_classify_spec(*d, rate)
            }
            (CheckId::DuplicateIngestion, CloudWatchEvidence::Ingestion(e)) => {
                duplicate_classify_spec(e, rate)
            }
            _ => Classification::NotEligible,
        }
    }
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == flux_core::checked_mul_fits(left, right),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
fn checked_mul(left: i128, right: i128) -> Option<i128> {
    flux_core::checked_monthly_savings(left, right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_add_fits(left, right),
    result.is_some() ==> result->Some_0 as int == left as int + right as int,
))]
fn checked_add(left: i128, right: i128) -> Option<i128> {
    left.checked_add(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == matches_candidate_spec(*d, fingerprint, period),
))]
fn matches_candidate(d: &DestinationIngestion, fingerprint: i128, period: i128) -> bool {
    d.billed && d.source_fingerprint == fingerprint && d.period_day == period
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == matches_matching_spec(*d, fingerprint, period),
))]
fn matches_matching(d: &DestinationIngestion, fingerprint: i128, period: i128) -> bool {
    matches_candidate(d, fingerprint, period) && d.ingested_bytes > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == validate_destination_spec(*d),
))]
fn validate_destination(d: &DestinationIngestion) -> Result<(), NotAssessedReason> {
    if d.ingested_bytes < 0 {
        Err(NotAssessedReason::InvalidQuantity)
    } else {
        match d.billed_gb_month {
            None => Err(NotAssessedReason::MissingBilledQuantity),
            Some(gb) if gb < 0 => Err(NotAssessedReason::InvalidQuantity),
            Some(gb) if d.ingested_bytes == 0 && gb > 0 => Err(NotAssessedReason::InvalidQuantity),
            Some(_) => Ok(()),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == price_incremental_spec(quantity, rate),
))]
fn price_incremental(quantity: i128, rate: Option<i128>) -> Classification {
    match rate {
        None => Classification::NotAssessed(NotAssessedReason::MissingRate),
        Some(r) if r < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
        Some(_) if quantity == 0 => Classification::HygieneOnly,
        Some(r) => match flux_core::checked_monthly_savings(quantity, r) {
            Some(savings) => Classification::Priced {
                monthly_savings: savings,
            },
            None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result as int == count_prefix_spec(
        evidence.destinations@,
        evidence.destinations.len() as int,
        fingerprint,
        period,
    ),
))]
fn count_matching(evidence: &DuplicateIngestionEvidence, fingerprint: i128, period: i128) -> usize {
    let mut count = 0_usize;
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            0 <= index <= evidence.destinations.len(),
            count <= index,
            count as int == count_prefix_spec(
                evidence.destinations@,
                index as int,
                fingerprint,
                period,
            ),
        decreases evidence.destinations.len() - index,
    ))]
    while index < evidence.destinations.len() {
        #[cfg(inventory_verus)]
        proof! {
            assert(index < evidence.destinations.len());
        }
        let destination = {
            #[cfg(inventory_verus)]
            {
                evidence.destinations[index]
            }
            #[cfg(not(inventory_verus))]
            {
                let Some(destination) = evidence.destinations.get(index).copied() else {
                    break;
                };
                destination
            }
        };
        if matches_matching(&destination, fingerprint, period) {
            count = count.saturating_add(1);
        }
        index = index.saturating_add(1);
    }
    count
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == evidence.primary_group_id,
))]
fn duplicate_primary_group(
    evidence: &DuplicateIngestionEvidence,
    fingerprint: i128,
    period: i128,
) -> Option<i128> {
    #[cfg(not(inventory_verus))]
    let _ = (fingerprint, period);
    evidence.primary_group_id
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
        end <= evidence.destinations.len(),
    ensures result == duplicate_group_prefix_spec(
        evidence.destinations@,
        end as int,
        fingerprint,
        period,
        group_id,
    ),
))]
fn duplicate_group_seen_before(
    evidence: &DuplicateIngestionEvidence,
    end: usize,
    fingerprint: i128,
    period: i128,
    group_id: i128,
) -> bool {
    let mut index = 0_usize;
    let mut seen = false;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            0 <= index <= end,
            end <= evidence.destinations.len(),
            index <= evidence.destinations.len(),
            seen == duplicate_group_prefix_spec(
                evidence.destinations@,
                index as int,
                fingerprint,
                period,
                group_id,
            ),
        decreases end - index,
    ))]
    while index < end {
        #[cfg(inventory_verus)]
        proof! {
            assert(index < end);
        }
        let d = {
            #[cfg(inventory_verus)]
            {
                evidence.destinations[index]
            }
            #[cfg(not(inventory_verus))]
            {
                let Some(d) = evidence.destinations.get(index).copied() else {
                    break;
                };
                d
            }
        };
        if d.group_id == group_id && matches_matching(&d, fingerprint, period) {
            seen = true;
        }
        index = index.saturating_add(1);
    }
    seen
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == validate_prefix_spec(
        evidence.destinations@,
        evidence.destinations.len() as int,
        fingerprint,
        period,
    ),
))]
fn validate_duplicate_matching(
    evidence: &DuplicateIngestionEvidence,
    fingerprint: i128,
    period: i128,
) -> Result<(), NotAssessedReason> {
    let mut index = 0_usize;
    let mut result = Ok(());
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            0 <= index <= evidence.destinations.len(),
            validate_prefix_spec(
                evidence.destinations@,
                index as int,
                fingerprint,
                period,
            ) == result,
        decreases evidence.destinations.len() - index,
    ))]
    while index < evidence.destinations.len() {
        #[cfg(inventory_verus)]
        proof! {
            assert(index < evidence.destinations.len());
        }
        let d = {
            #[cfg(inventory_verus)]
            {
                evidence.destinations[index]
            }
            #[cfg(not(inventory_verus))]
            {
                let Some(d) = evidence.destinations.get(index).copied() else {
                    break;
                };
                d
            }
        };
        if result.is_ok() && matches_candidate(&d, fingerprint, period) {
            result = if matches_matching(&d, fingerprint, period)
                && duplicate_group_seen_before(evidence, index, fingerprint, period, d.group_id)
            {
                Err(NotAssessedReason::DuplicateDestination)
            } else {
                validate_destination(&d)
            };
        }
        index = index.saturating_add(1);
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == incremental_prefix_spec(
        evidence.destinations@,
        evidence.destinations.len() as int,
        primary_group,
        fingerprint,
        period,
        0,
    ),
))]
fn duplicate_incremental_gb(
    evidence: &DuplicateIngestionEvidence,
    primary_group: i128,
    fingerprint: i128,
    period: i128,
) -> Result<i128, NotAssessedReason> {
    let mut result = Ok(0_i128);
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            0 <= index <= evidence.destinations.len(),
            incremental_prefix_spec(
                evidence.destinations@,
                index as int,
                primary_group,
                fingerprint,
                period,
                0,
            ) == result,
        decreases evidence.destinations.len() - index,
    ))]
    while index < evidence.destinations.len() {
        #[cfg(inventory_verus)]
        proof! {
            assert(index < evidence.destinations.len());
        }
        let d = {
            #[cfg(inventory_verus)]
            {
                evidence.destinations[index]
            }
            #[cfg(not(inventory_verus))]
            {
                let Some(d) = evidence.destinations.get(index).copied() else {
                    break;
                };
                d
            }
        };
        if result.is_ok()
            && matches_matching(&d, fingerprint, period)
            && d.group_id != primary_group
        {
            result = match d.billed_gb_month {
                None => Err(NotAssessedReason::MissingBilledQuantity),
                Some(gb) => match result {
                    Ok(incremental) => match checked_add(incremental, gb) {
                        Some(next) => Ok(next),
                        None => Err(NotAssessedReason::ArithmeticOverflow),
                    },
                    Err(reason) => Err(reason),
                },
            };
        }
        index = index.saturating_add(1);
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == debug_classify_spec(evidence, rate),
))]
fn debug_classify(evidence: DebugLogEvidence, rate: Option<i128>) -> Classification {
    match evidence.retention_status {
        DebugRetentionStatus::ActiveRetention
        | DebugRetentionStatus::SecurityOrDebuggingException => {
            return Classification::NotAssessed(NotAssessedReason::ProtectedOrExempt);
        }
        DebugRetentionStatus::Unknown => {
            return Classification::NotAssessed(NotAssessedReason::ProtectionStateUnknown);
        }
        DebugRetentionStatus::Eligible => {}
    }
    match evidence.environment_tag {
        None => Classification::NotAssessed(NotAssessedReason::MissingEnvironmentTag),
        Some(EnvironmentTag::Production) => Classification::NotEligible,
        Some(EnvironmentTag::Debug) => {
            let Some(age) = evidence.last_event_age_days else {
                return Classification::NotAssessed(NotAssessedReason::MissingLastEventCoverage);
            };
            if !flux_core::debug_age_is_admissible(age) {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            if !flux_core::debug_age_exceeds_threshold(age) {
                return Classification::BelowThreshold {
                    observed: age,
                    threshold: DEBUG_RETENTION_THRESHOLD_DAYS,
                };
            }
            let Some(bytes) = evidence.retained_bytes else {
                return Classification::NotAssessed(NotAssessedReason::MissingRetainedBytes);
            };
            if bytes < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            if bytes == 0 {
                return Classification::BelowThreshold {
                    observed: 0,
                    threshold: 1,
                };
            }
            let Some(gb) = evidence.billed_gb_month else {
                return Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity);
            };
            if gb < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            price_incremental(gb, rate)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result as int == value as int,))]
fn usize_to_i128(value: usize) -> i128 {
    #[cfg(inventory_verus)]
    {
        value as i128
    }
    #[cfg(not(inventory_verus))]
    {
        i128::try_from(value).unwrap_or(i128::MAX)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == duplicate_classify_spec(evidence, rate),
))]
fn duplicate_classify(evidence: &DuplicateIngestionEvidence, rate: Option<i128>) -> Classification {
    match evidence.replication_status {
        ReplicationStatus::IntentionallyReplicated => {
            return Classification::NotAssessed(NotAssessedReason::IntentionalReplicationExcluded);
        }
        ReplicationStatus::Unknown => {
            return Classification::NotAssessed(NotAssessedReason::MissingReplicationEvidence);
        }
        ReplicationStatus::ConfirmedNotReplicated => {}
    }
    let Some(period) = evidence.observation_period_day else {
        return Classification::NotAssessed(NotAssessedReason::MissingObservationPeriod);
    };
    if !flux_core::duplicate_period_is_admissible(period) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    match evidence.link_coverage {
        LinkCoverage::Partial => {
            return Classification::NotAssessed(NotAssessedReason::MissingSourceLinkage);
        }
        LinkCoverage::Complete => {}
    }
    if let Err(reason) = validate_duplicate_matching(evidence, evidence.primary_fingerprint, period)
    {
        return Classification::NotAssessed(reason);
    }
    let count = count_matching(evidence, evidence.primary_fingerprint, period);
    #[cfg(inventory_verus)]
    proof! {
        assert(count as int == count_prefix_spec(
            evidence.destinations@,
            evidence.destinations.len() as int,
            evidence.primary_fingerprint,
            period,
        ));
        assert((count as int) < (DUPLICATE_MIN_DESTINATIONS as int)
            <==> !(count >= DUPLICATE_MIN_DESTINATIONS));
        assert((count as i128) as int == count as int);
        assert((DUPLICATE_MIN_DESTINATIONS as i128) as int
            == DUPLICATE_MIN_DESTINATIONS as int);
    }
    if !flux_core::duplicate_destination_threshold_met(count) {
        return Classification::BelowThreshold {
            observed: usize_to_i128(count),
            threshold: usize_to_i128(DUPLICATE_MIN_DESTINATIONS),
        };
    }
    let Some(primary_group) =
        duplicate_primary_group(evidence, evidence.primary_fingerprint, period)
    else {
        return Classification::NotAssessed(NotAssessedReason::MissingPrimaryDestination);
    };
    if !duplicate_group_seen_before(
        evidence,
        evidence.destinations.len(),
        evidence.primary_fingerprint,
        period,
        primary_group,
    ) {
        return Classification::NotAssessed(NotAssessedReason::MissingPrimaryDestination);
    }
    let incremental = match duplicate_incremental_gb(
        evidence,
        primary_group,
        evidence.primary_fingerprint,
        period,
    ) {
        Ok(incremental) => incremental,
        Err(reason) => return Classification::NotAssessed(reason),
    };
    price_incremental(incremental, rate)
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, &evidence, rate),
))]
pub fn classify(
    check: CheckId,
    evidence: CloudWatchEvidence,
    rate: Option<i128>,
) -> Classification {
    match (check, &evidence) {
        (CheckId::OldDebugRetention, CloudWatchEvidence::DebugLog(d)) => debug_classify(*d, rate),
        (CheckId::DuplicateIngestion, CloudWatchEvidence::Ingestion(e)) => {
            duplicate_classify(e, rate)
        }
        _ => Classification::NotEligible,
    }
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (Classification::Priced { monthly_savings: 6 }),
))]
fn verified_debug_age_31_example() -> Classification {
    classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(DebugLogEvidence {
            supplier_resource_digest: [0; 32],
            supplier_source_digest: [0; 32],
            environment_tag: Some(EnvironmentTag::Debug),
            retention_status: DebugRetentionStatus::Eligible,
            last_event_age_days: Some(31),
            retained_bytes: Some(500),
            billed_gb_month: Some(2),
        }),
        Some(3),
    )
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (Classification::BelowThreshold { observed: 1, threshold: 2 }),
))]
fn verified_one_destination_is_below_threshold() -> Classification {
    let evidence = DuplicateIngestionEvidence {
        supplier_resource_digest: [0; 32],
        supplier_source_digest: [0; 32],
        primary_fingerprint: 7,
        primary_group_id: Some(1),
        link_coverage: LinkCoverage::Complete,
        replication_status: ReplicationStatus::ConfirmedNotReplicated,
        observation_period_day: Some(100),
        destinations: vec![DestinationIngestion {
            group_id: 1,
            source_fingerprint: 7,
            billed: true,
            period_day: 100,
            ingested_bytes: 1000,
            billed_gb_month: Some(1),
        }],
    };
    let result = duplicate_classify(&evidence, Some(4));
    proof! {
        reveal(duplicate_classify_spec);
        reveal_with_fuel(validate_prefix_spec, 2);
        reveal_with_fuel(count_prefix_spec, 2);
        reveal(validate_destination_spec);
        reveal(matches_candidate_spec);
        reveal(matches_matching_spec);
        reveal(duplicate_group_prefix_spec);
        assert(result == (Classification::BelowThreshold { observed: 1, threshold: 2 }));
    }
    result
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (Classification::BelowThreshold { observed: 0, threshold: 2 }),
))]
fn verified_zero_byte_destinations_are_not_duplicates() -> Classification {
    let evidence = DuplicateIngestionEvidence {
        supplier_resource_digest: [0; 32],
        supplier_source_digest: [0; 32],
        primary_fingerprint: 7,
        primary_group_id: None,
        link_coverage: LinkCoverage::Complete,
        replication_status: ReplicationStatus::ConfirmedNotReplicated,
        observation_period_day: Some(100),
        destinations: vec![
            DestinationIngestion {
                group_id: 1,
                source_fingerprint: 7,
                billed: true,
                period_day: 100,
                ingested_bytes: 0,
                billed_gb_month: Some(0),
            },
            DestinationIngestion {
                group_id: 2,
                source_fingerprint: 7,
                billed: true,
                period_day: 100,
                ingested_bytes: 0,
                billed_gb_month: Some(0),
            },
        ],
    };
    let result = duplicate_classify(&evidence, Some(4));
    proof! {
        reveal(duplicate_classify_spec);
        reveal_with_fuel(validate_prefix_spec, 3);
        reveal(validate_destination_spec);
        reveal(matches_candidate_spec);
        reveal(matches_matching_spec);
        reveal_with_fuel(count_prefix_spec, 3);
        assert(result == (Classification::BelowThreshold { observed: 0, threshold: 2 }));
    }
    result
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
))]
fn verified_zero_bytes_with_positive_billing_conflicts() -> Classification {
    let evidence = DuplicateIngestionEvidence {
        supplier_resource_digest: [0; 32],
        supplier_source_digest: [0; 32],
        primary_fingerprint: 7,
        primary_group_id: Some(1),
        link_coverage: LinkCoverage::Complete,
        replication_status: ReplicationStatus::ConfirmedNotReplicated,
        observation_period_day: Some(100),
        destinations: vec![
            DestinationIngestion {
                group_id: 1,
                source_fingerprint: 7,
                billed: true,
                period_day: 100,
                ingested_bytes: 0,
                billed_gb_month: Some(2),
            },
            DestinationIngestion {
                group_id: 2,
                source_fingerprint: 7,
                billed: true,
                period_day: 100,
                ingested_bytes: 0,
                billed_gb_month: Some(1),
            },
        ],
    };
    let result = duplicate_classify(&evidence, Some(4));
    proof! {
        reveal(duplicate_classify_spec);
        reveal_with_fuel(validate_prefix_spec, 3);
        reveal(validate_destination_spec);
        reveal(matches_candidate_spec);
        reveal(matches_matching_spec);
        reveal_with_fuel(count_prefix_spec, 3);
        assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    }
    result
}
#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (Classification::Priced { monthly_savings: 4 }),
))]
fn verified_two_destination_example() -> Classification {
    let evidence = DuplicateIngestionEvidence {
        supplier_resource_digest: [0; 32],
        supplier_source_digest: [0; 32],
        primary_fingerprint: 7,
        primary_group_id: Some(1),
        link_coverage: LinkCoverage::Complete,
        replication_status: ReplicationStatus::ConfirmedNotReplicated,
        observation_period_day: Some(100),
        destinations: vec![
            DestinationIngestion {
                group_id: 1,
                source_fingerprint: 7,
                billed: true,
                period_day: 100,
                ingested_bytes: 1000,
                billed_gb_month: Some(2),
            },
            DestinationIngestion {
                group_id: 2,
                source_fingerprint: 7,
                billed: true,
                period_day: 100,
                ingested_bytes: 1000,
                billed_gb_month: Some(1),
            },
        ],
    };
    let result = duplicate_classify(&evidence, Some(4));
    proof! {
        reveal(duplicate_classify_spec);
        reveal_with_fuel(count_prefix_spec, 3);
        reveal_with_fuel(validate_prefix_spec, 3);
        reveal_with_fuel(duplicate_group_prefix_spec, 3);
        reveal_with_fuel(incremental_prefix_spec, 3);
        reveal(validate_destination_spec);
        reveal(matches_matching_spec);
        reveal(price_incremental_spec);
        assert(result == (Classification::Priced { monthly_savings: 4 }));
    }
    result
}

fn classify_with_rate(
    check: CheckId,
    evidence: CloudWatchEvidence,
    rate: Option<i128>,
) -> Classification {
    match (check, &evidence) {
        (CheckId::OldDebugRetention, CloudWatchEvidence::DebugLog(d)) => debug_classify(*d, rate),
        (CheckId::DuplicateIngestion, CloudWatchEvidence::Ingestion(e)) => {
            duplicate_classify(e, rate)
        }
        _ => Classification::NotEligible,
    }
}

#[cfg(not(inventory_verus))]
fn proven_priced_quantity(
    check: CheckId,
    evidence: CloudWatchEvidence,
) -> Result<i128, Classification> {
    match classify_with_rate(check, evidence, Some(1)) {
        Classification::Priced { monthly_savings } => Ok(monthly_savings),
        other @ (Classification::HygieneOnly
        | Classification::BelowThreshold { .. }
        | Classification::NotEligible
        | Classification::NotAssessed(_)) => Err(other),
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchQuoteOutcome {
    classification: Classification,
    currency: Currency,
}

#[cfg(not(inventory_verus))]
impl CloudWatchQuoteOutcome {
    read_fields! {
        const_take classification: Classification;
        const_take currency: Currency;
    }
}

#[cfg(not(inventory_verus))]
fn quote_is_not_newer_than_finding(query: ItemRateQuery<'_>, finding: FindingView<'_>) -> bool {
    let Ok(timestamp_seconds) = i64::try_from(
        finding
            .finding()
            .envelope()
            .observed_at_ms()
            .div_euclid(1_000),
    ) else {
        return false;
    };
    let date = query.at.date();
    let Ok(month) = time::Month::try_from(date.month()) else {
        return false;
    };
    let Ok(quote_date) = time::Date::from_calendar_date(i32::from(date.year()), month, date.day())
    else {
        return false;
    };
    let second_of_day = query.at.second_of_day();
    let hour = u8::try_from(second_of_day / 3_600);
    let minute = u8::try_from((second_of_day % 3_600) / 60);
    let second = u8::try_from(second_of_day % 60);
    let (Ok(resolved_hour), Ok(resolved_minute), Ok(resolved_second)) = (hour, minute, second)
    else {
        return false;
    };
    let Ok(quote_time) = time::Time::from_hms(resolved_hour, resolved_minute, resolved_second)
    else {
        return false;
    };
    let quote_timestamp = quote_date
        .with_time(quote_time)
        .assume_utc()
        .unix_timestamp();
    quote_timestamp <= timestamp_seconds
}

#[cfg(not(inventory_verus))]
fn cloudwatch_quote_binding_matches(
    index: &PriceIndex,
    query: ItemRateQuery<'_>,
    priced: &crate::prices::quote::PricedItemRate<'_, '_>,
) -> bool {
    let selected = priced.selected();
    let candidate = selected.candidate();
    let publication_is_current = PriceInstant::parse(index.publication_timestamp())
        .is_ok_and(|published_at| published_at <= query.at);
    publication_is_current
        && index.partition() == query.partition
        && query
            .dimensions
            .iter()
            .any(|(key, value)| *key == "servicecode" && *value == query.service_code)
        && index.region() == query.region
        && index.source_date() <= query.at.date()
        && selected.source().partition() == query.partition
        && selected.source().region() == query.region
        && selected.source().source_date() == index.source_date()
        && selected.source().source_sha256() == index.source_sha256()
        && selected.offer().sku() == candidate.sku
        && query.dimensions.iter().all(|(key, value)| {
            selected
                .offer()
                .dimensions()
                .iter()
                .any(|(offer_key, offer_value)| offer_key == key && offer_value == value)
        })
        && selected.rate().dimension_code() == candidate.dimension_code
        && selected.rate().term_type() == query.term_type
        && selected.rate().unit() == "GB-Mo"
        && selected.rate().as_rate().is_some_and(|rate| {
            rate.unit() == Unit::GBMonth
                && rate.amount().currency() == query.currency
                && rate.rate_date() == selected.rate().effective_interval().starts_on()
        })
        && selected
            .rate()
            .effective_interval()
            .contains_instant(query.at)
        && priced.priced().amount().currency() == query.currency
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn classify_with_prices(
    check: CheckId,
    evidence: CloudWatchEvidence,
    index: &PriceIndex,
    query: ItemRateQuery<'_>,
) -> CloudWatchQuoteOutcome {
    let classification = match proven_priced_quantity(check, evidence) {
        Err(outcome) => outcome,
        Ok(_quantity)
            if query.service_code != "AmazonCloudWatch" || query.term_type != "OnDemand" =>
        {
            Classification::NotAssessed(NotAssessedReason::PriceUnavailable)
        }
        Ok(_quantity) if query.currency != Currency::USD => {
            Classification::NotAssessed(NotAssessedReason::PriceUnavailable)
        }
        Ok(quantity) => cloudwatch_scaled_classification(index, query, quantity),
    };
    CloudWatchQuoteOutcome {
        classification,
        currency: query.currency,
    }
}

fn cloudwatch_scaled_classification(
    index: &PriceIndex,
    query: ItemRateQuery<'_>,
    quantity: i128,
) -> Classification {
    let Some(scaled_quantity) = quantity.checked_mul(10_000_000_000) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    let Ok(usage) = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(scaled_quantity))
    else {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    };
    match price_item_quantity(index, query, usage) {
        Ok(priced) if cloudwatch_quote_binding_matches(index, query, &priced) => {
            Classification::Priced {
                monthly_savings: priced.priced().amount().scaled_units(),
            }
        }
        Ok(_) | Err(_) => Classification::NotAssessed(NotAssessedReason::PriceUnavailable),
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupSafety {
    Unknown,
    Clear,
    Protected,
    RetentionExempt,
}

#[cfg(not(inventory_verus))]
pub struct SavingsCandidate<'a> {
    finding: FindingView<'a>,
    check: CheckId,
    classification: Classification,
    currency: Currency,
    amount: Option<String>,
}

#[cfg(not(inventory_verus))]
impl<'a> SavingsCandidate<'a> {
    fn formatted_amount(classification: Classification) -> Option<String> {
        match classification {
            Classification::Priced { monthly_savings } => Some(crate::waste::decimal::scaled(
                monthly_savings,
                crate::waste::decimal::Style::Compact,
            )),
            Classification::HygieneOnly
            | Classification::BelowThreshold { .. }
            | Classification::NotEligible
            | Classification::NotAssessed(_) => None,
        }
    }

    #[must_use]
    pub fn new(
        finding: FindingView<'a>,
        check: CheckId,
        evidence: CloudWatchEvidence,
        index: &PriceIndex,
        query: ItemRateQuery<'_>,
        cleanup_safety: CleanupSafety,
    ) -> Self {
        let evidence_binding_matches =
            cloudwatch_evidence_reference(check, &evidence, finding.finding().evidence_source())
                == finding.finding().selected_provenance().evidence_reference()
                && cloudwatch_evidence_supplier_matches(
                    &evidence,
                    finding.resource(),
                    finding.finding().evidence_source(),
                );
        let outcome = classify_with_prices(check, evidence, index, query);
        let quote_matches_resource_region =
            query.region.as_str() == finding.resource().region.as_str();
        let quote_not_newer_than_finding = quote_is_not_newer_than_finding(query, finding);
        let finding_matches_check = finding.finding().rule_id() == finding_rule_id(check)
            && finding.resource().kind.as_str() == "AWS::Logs::LogGroup";
        let quote_matches_finding = quote_binding_classification(
            outcome.classification(),
            finding_matches_check,
            evidence_binding_matches,
            quote_matches_resource_region && quote_not_newer_than_finding,
        );
        let classification = match (quote_matches_finding, cleanup_safety) {
            (Classification::Priced { .. }, CleanupSafety::Unknown) => {
                Classification::NotAssessed(NotAssessedReason::ProtectionStateUnknown)
            }
            (
                Classification::Priced { .. },
                CleanupSafety::Protected | CleanupSafety::RetentionExempt,
            ) => Classification::NotAssessed(NotAssessedReason::ProtectedOrExempt),
            (classification, _) => classification,
        };
        let amount = Self::formatted_amount(classification);
        Self {
            finding,
            check,
            classification,
            currency: outcome.currency(),
            amount,
        }
    }
}

#[cfg(not(inventory_verus))]
pub struct CloudWatchEvidenceBinding<'a> {
    evidence: CloudWatchEvidence,
    finding: FindingView<'a>,
    evidence_commitment: EvidenceReference,
    check: CheckId,
}

#[cfg(not(inventory_verus))]
impl<'a> CloudWatchEvidenceBinding<'a> {
    #[must_use]
    pub fn new(
        finding: FindingView<'a>,
        check: CheckId,
        evidence: CloudWatchEvidence,
    ) -> Option<Self> {
        let evidence_commitment =
            cloudwatch_evidence_reference(check, &evidence, finding.finding().evidence_source());
        if evidence_commitment != finding.finding().selected_provenance().evidence_reference()
            || !cloudwatch_evidence_supplier_matches(
                &evidence,
                finding.resource(),
                finding.finding().evidence_source(),
            )
        {
            return None;
        }
        Some(Self {
            evidence,
            finding,
            evidence_commitment,
            check,
        })
    }
}

#[cfg(not(inventory_verus))]
pub struct CloudWatchSavingsInput<'a> {
    pub check: CheckId,
    pub evidence: CloudWatchEvidenceBinding<'a>,
    pub finding_stable_id: [u8; crate::evidence::fact::STABLE_ID_BYTES],
    pub subject_key: &'a [u8],
    pub evidence_source: &'a [u8],
    pub query: ItemRateQuery<'a>,
    pub cleanup_safety: CleanupSafety,
}

#[cfg(not(inventory_verus))]
#[derive(Debug, thiserror::Error)]
pub enum CloudWatchSavingsError {
    #[error("candidate count {actual} exceeds maximum {max}")]
    TooManyCandidates { actual: usize, max: usize },
    #[error("conflicting outcomes for one subject and CloudWatch check")]
    ConflictingOutcome,
    #[error("priced outcome amount does not match its computed savings")]
    AmountMismatch,
    #[error("candidate quote currency does not match savings output currency")]
    CurrencyMismatch,
    #[error("priced savings must use a monthly billing period")]
    BillingPeriodMismatch,
    #[error("unable to allocate bounded savings candidates")]
    Allocation,
    #[error("CloudWatch evidence does not bind to exactly one current finding")]
    UnboundFinding,
    #[error("invalid savings recommendation: {0}")]
    Input(#[from] SavingsInputError),
    #[error("savings projection failed: {0}")]
    Projection(#[from] SavingsProjectionError),
}

#[cfg(not(inventory_verus))]
pub fn publish_savings_batch<'view, 'data>(
    view: &'view AssessmentView<'data>,
    safe_report: &ShareSafeReport,
    inputs: &[CloudWatchSavingsInput<'data>],
    index: &PriceIndex,
    currency: &'data str,
    period: BillingPeriod,
) -> Result<String, CloudWatchSavingsError>
where
    'view: 'data,
{
    if inputs.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(CloudWatchSavingsError::TooManyCandidates {
            actual: inputs.len(),
            max: MAX_SAVINGS_RECOMMENDATIONS,
        });
    }
    let mut candidates = Vec::new();
    candidates
        .try_reserve_exact(inputs.len())
        .map_err(|_| CloudWatchSavingsError::Allocation)?;
    for input in inputs {
        let mut matches = view.findings().filter(|finding| {
            finding.finding().stable_id().as_bytes() == &input.finding_stable_id
                && finding.finding().rule_id() == finding_rule_id(input.check)
                && finding.finding().subject_key() == input.subject_key
                && finding.finding().evidence_source() == input.evidence_source
                && finding.resource().kind.as_str() == "AWS::Logs::LogGroup"
        });
        let Some(finding) = matches.next() else {
            return Err(CloudWatchSavingsError::UnboundFinding);
        };
        if matches.next().is_some()
            || input.evidence.finding != finding
            || input.evidence.check != input.check
            || input.evidence.evidence_commitment
                != finding.finding().selected_provenance().evidence_reference()
            || input.evidence.evidence_commitment
                != cloudwatch_evidence_reference(
                    input.check,
                    &input.evidence.evidence,
                    finding.finding().evidence_source(),
                )
            || !cloudwatch_evidence_supplier_matches(
                &input.evidence.evidence,
                finding.resource(),
                finding.finding().evidence_source(),
            )
        {
            return Err(CloudWatchSavingsError::UnboundFinding);
        }
        let candidate = SavingsCandidate::new(
            finding,
            input.check,
            input.evidence.evidence.clone(),
            index,
            input.query,
            input.cleanup_safety,
        );
        candidates.push(candidate);
    }
    encode_savings_candidates(view, safe_report, &candidates, currency, period)
}

#[cfg(not(inventory_verus))]
fn validate_savings_candidates(
    candidates: &[SavingsCandidate<'_>],
    currency: &str,
    period: BillingPeriod,
) -> Result<(), CloudWatchSavingsError> {
    if candidates.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(CloudWatchSavingsError::TooManyCandidates {
            actual: candidates.len(),
            max: MAX_SAVINGS_RECOMMENDATIONS,
        });
    }
    let output_currency =
        Currency::parse(currency).map_err(|_| SavingsInputError::InvalidCurrency)?;
    for candidate in candidates {
        let Classification::Priced { monthly_savings } = candidate.classification else {
            continue;
        };
        let text = candidate
            .amount
            .as_deref()
            .ok_or(CloudWatchSavingsError::AmountMismatch)?;
        if monthly_savings < 0
            || DecimalScaled::parse(text).map(DecimalScaled::scaled_units) != Ok(monthly_savings)
        {
            return Err(CloudWatchSavingsError::AmountMismatch);
        }
        if candidate.currency != Currency::USD || output_currency != Currency::USD {
            return Err(CloudWatchSavingsError::CurrencyMismatch);
        }
        if period != BillingPeriod::Monthly {
            return Err(CloudWatchSavingsError::BillingPeriodMismatch);
        }
    }
    if output_currency != Currency::USD {
        return Err(CloudWatchSavingsError::CurrencyMismatch);
    }
    Ok(())
}

#[cfg(not(inventory_verus))]
fn savings_input<'a>(
    candidate: &'a SavingsCandidate<'a>,
    currency: &'a str,
    period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'a>>, CloudWatchSavingsError> {
    let amount = match candidate.classification {
        Classification::Priced { monthly_savings } => {
            let text = candidate
                .amount
                .as_deref()
                .ok_or(CloudWatchSavingsError::AmountMismatch)?;
            if monthly_savings < 0
                || DecimalScaled::parse(text).map(DecimalScaled::scaled_units)
                    != Ok(monthly_savings)
            {
                return Err(CloudWatchSavingsError::AmountMismatch);
            }
            Some(text)
        }
        Classification::NotAssessed(_) if candidate.amount.is_none() => None,
        Classification::HygieneOnly
        | Classification::BelowThreshold { .. }
        | Classification::NotEligible
        | Classification::NotAssessed(_) => return Ok(None),
    };
    if amount.is_some() {
        validate_priced_metadata(currency, period)?;
    }
    Ok(Some(SavingsRecommendationInput::new(
        candidate.finding,
        amount,
        currency,
        period,
    )?))
}

#[cfg(not(inventory_verus))]
pub fn encode_savings_candidates<'view, 'data>(
    view: &'view AssessmentView<'data>,
    safe_report: &ShareSafeReport,
    candidates: &'data [SavingsCandidate<'data>],
    currency: &'data str,
    period: BillingPeriod,
) -> Result<String, CloudWatchSavingsError>
where
    'view: 'data,
{
    validate_savings_candidates(candidates, currency, period)?;
    let mut seen = crate::waste::live_consumer::FirstSeen::try_new(
        candidates.len(),
        CloudWatchSavingsError::Allocation,
    )?;
    let mut inputs: Vec<SavingsRecommendationInput<'data>> = Vec::new();
    inputs
        .try_reserve_exact(candidates.len())
        .map_err(|_| CloudWatchSavingsError::Allocation)?;
    for candidate in candidates {
        if !crate::waste::priced_consumer::is_current_finding(view, &candidate.finding) {
            continue;
        }
        let key = (
            candidate.check.as_str(),
            candidate.finding.finding().subject_key(),
            candidate.finding.resource(),
        );
        if let Some(previous) = seen.prior(key, candidate) {
            reject_conflicting_cloudwatch_candidate(previous, candidate)?;
            continue;
        }
        if let Some(input) = savings_input(candidate, currency, period)? {
            inputs.push(input);
        }
    }
    Ok(encode_savings_csv(view, safe_report, &inputs)?)
}

#[cfg(not(inventory_verus))]
fn validate_priced_metadata(
    currency: &str,
    period: BillingPeriod,
) -> Result<(), CloudWatchSavingsError> {
    if currency != "USD" {
        return Err(CloudWatchSavingsError::CurrencyMismatch);
    }
    if period != BillingPeriod::Monthly {
        return Err(CloudWatchSavingsError::BillingPeriodMismatch);
    }
    Ok(())
}

fn quote_binding_classification(
    classification: Classification,
    finding_matches_check: bool,
    evidence_binding_matches: bool,
    quote_matches_region_and_age: bool,
) -> Classification {
    if !finding_matches_check {
        return Classification::NotEligible;
    }
    if !evidence_binding_matches {
        return Classification::NotAssessed(NotAssessedReason::EvidenceBindingMismatch);
    }
    if quote_matches_region_and_age {
        return classification;
    }
    match classification {
        Classification::Priced { .. } => {
            Classification::NotAssessed(NotAssessedReason::PriceUnavailable)
        }
        classification @ (Classification::HygieneOnly
        | Classification::BelowThreshold { .. }
        | Classification::NotEligible
        | Classification::NotAssessed(_)) => classification,
    }
}

fn reject_conflicting_cloudwatch_candidate<'data>(
    previous: &SavingsCandidate<'data>,
    candidate: &SavingsCandidate<'data>,
) -> Result<(), CloudWatchSavingsError> {
    if previous.classification == candidate.classification
        && previous.amount == candidate.amount
        && previous.finding.stable_id() == candidate.finding.stable_id()
        && previous.finding.finding() == candidate.finding.finding()
        && previous.finding.rank() == candidate.finding.rank()
        && previous.finding.finding().period() == candidate.finding.finding().period()
        && previous.finding.finding().selected_provenance()
            == candidate.finding.finding().selected_provenance()
    {
        return Ok(());
    }
    Err(CloudWatchSavingsError::ConflictingOutcome)
}

#[cfg(test)]
#[path = "wcloudwatch02/tests.rs"]
mod tests;
