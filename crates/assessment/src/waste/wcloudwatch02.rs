//! wcloudwatch02 — CloudWatch waste checks: `cloudwatch.old_debug_retention` and
//! `cloudwatch.duplicate_ingestion`.
//!
//! Pure, deterministic, table-driven; no I/O. Eligible kind: CloudWatch log
//! groups. AWS evidence sources: `logs:DescribeLogGroups` / `logs:DescribeLogStreams`
//! plus `cloudwatch:GetMetricData`. Units are immutable input dimensions:
//! retained bytes, billed GB-month, event age in days, ingestion bytes per
//! period. Thresholds are strict versioned policy constants: debug retention
//! flags only when the last event is strictly older than 30 days; duplicate
//! ingestion flags only when at least two billed destinations share one source
//! fingerprint inside one observation period and evidence confirms the
//! destinations are not intentionally replicating logs.
//!
//! Pricing joins only proven quantities: a resolved per-GB-month CloudWatch
//! quote bound to the regional SKU, rate dimension, currency and effective date.
//! Missing required evidence yields [`Classification::NotAssessed`], never a
//! zero, a negative, or a savings claim. A hygiene flag alone never
//! produces a billing claim — the priced component is the proven billed
//! GB-month quantity joined to the selected quote, and for duplicates the
//! incremental billed quantity is counted once per subject and ID.
//!
//! Each check ID is isolated: debug evidence only ever classifies under
//! `OldDebugRetention`, ingestion evidence only under `DuplicateIngestion`,
//! and only its own evidence and priced component are emitted. Exclusions:
//! security/audit logs, intentionally replicated logs, and active retention
//! exemptions are out of scope for these two IDs; duplicate ingestion requires
//! explicit replication status, and unknown status is not assessed. Remediation is owner-reviewed
//! (shorten retention only after approval; verify sink parity and remove
//! duplicate routing only by approved change), never executed here.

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
pub enum LinkCoverage {
    Complete,
    Partial,
}

/// Evidence-backed exclusion state for log-group replication.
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
    IntentionalReplicationExcluded,
    MissingReplicationEvidence,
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
    pub environment_tag: Option<EnvironmentTag>,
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
    pub primary_fingerprint: i128,
    pub link_coverage: LinkCoverage,
    /// Explicit evidence that this duplicate-ingestion candidate is not
    /// excluded because the destinations intentionally replicate logs.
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

#[cfg(inventory_verus)]
verus! {
    pub open spec fn checked_mul_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int * right as int
            && left as int * right as int <= i128::MAX as int
    }

    pub open spec fn checked_add_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int + right as int
            && left as int + right as int <= i128::MAX as int
    }

    pub open spec fn matches_matching_spec(
        d: DestinationIngestion,
        fingerprint: i128,
        period: i128,
    ) -> bool {
        d.billed && d.source_fingerprint == fingerprint && d.period_day == period
    }

    pub open spec fn validate_destination_spec(d: DestinationIngestion) -> Result<(), NotAssessedReason> {
        if d.ingested_bytes < 0 {
            Err(NotAssessedReason::InvalidQuantity)
        } else {
            match d.billed_gb_month {
                None => Err(NotAssessedReason::MissingBilledQuantity),
                Some(gb) if gb < 0 => Err(NotAssessedReason::InvalidQuantity),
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
        decreases end
        requires 0 <= end <= destinations.len()
    {
        if end == 0 {
            0
        } else {
            let previous = count_prefix_spec(destinations, end - 1, fingerprint, period);
            if matches_matching_spec(destinations[end - 1], fingerprint, period) {
                previous + 1
            } else {
                previous
            }
        }
    }

    pub open spec fn primary_prefix_spec(
        destinations: Seq<DestinationIngestion>,
        end: int,
        fingerprint: i128,
        period: i128,
    ) -> Option<i128>
        decreases end
        requires 0 <= end <= destinations.len()
    {
        if end == 0 {
            None
        } else {
            let previous = primary_prefix_spec(destinations, end - 1, fingerprint, period);
            let d = destinations[end - 1];
            if matches_matching_spec(d, fingerprint, period) {
                match previous {
                    None => Some(d.group_id),
                    Some(current) => Some(if d.group_id < current { d.group_id } else { current }),
                }
            } else {
                previous
            }
        }
    }

    pub open spec fn duplicate_group_prefix_spec(
        destinations: Seq<DestinationIngestion>,
        end: int,
        fingerprint: i128,
        period: i128,
        group_id: i128,
    ) -> bool
        decreases end
        requires 0 <= end <= destinations.len()
    {
        if end == 0 {
            false
        } else {
            let d = destinations[end - 1];
            duplicate_group_prefix_spec(destinations, end - 1, fingerprint, period, group_id)
                || (d.group_id == group_id && matches_matching_spec(d, fingerprint, period))
        }
    }
    pub open spec fn validate_prefix_spec(
        destinations: Seq<DestinationIngestion>,
        end: int,
        fingerprint: i128,
        period: i128,
    ) -> Result<(), NotAssessedReason>
        decreases end
        requires 0 <= end <= destinations.len()
    {
        if end == 0 {
            Ok(())
        } else {
            match validate_prefix_spec(destinations, end - 1, fingerprint, period) {
                Err(reason) => Err(reason),
                Ok(()) => {
                    let d = destinations[end - 1];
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
                    } else if matches_matching_spec(d, fingerprint, period) {
                        validate_destination_spec(d)
                    } else {
                        Ok(())
                    }
                }
            }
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
        decreases end
        requires 0 <= end <= destinations.len()
    {
        if end == 0 {
            Ok(initial)
        } else {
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
        }
    }

    pub open spec fn price_incremental_spec(quantity: i128, rate: Option<i128>) -> Classification {
        match rate {
            None => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(r) if r < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(_) if quantity == 0 => Classification::HygieneOnly,
            Some(r) => {
                if checked_mul_fits(quantity, r) {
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
        match d.environment_tag {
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
        }
    }

    pub open spec fn duplicate_classify_spec(
        evidence: &DuplicateIngestionEvidence,
        rate: Option<i128>,
    ) -> Classification {
        if evidence.replication_status == ReplicationStatus::IntentionallyReplicated {
            Classification::NotAssessed(NotAssessedReason::IntentionalReplicationExcluded)
        } else if evidence.replication_status == ReplicationStatus::Unknown {
            Classification::NotAssessed(NotAssessedReason::MissingReplicationEvidence)
        } else {
            match evidence.observation_period_day {
            None => Classification::NotAssessed(NotAssessedReason::MissingObservationPeriod),
            Some(period) if period < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            Some(period) => {
                if evidence.link_coverage != LinkCoverage::Complete {
                    Classification::NotAssessed(NotAssessedReason::MissingSourceLinkage)
                } else {
                    let destinations = evidence.destinations@;
                    let count = count_prefix_spec(
                        destinations,
                        destinations.len(),
                        evidence.primary_fingerprint,
                        period,
                    );
                    if count < DUPLICATE_MIN_DESTINATIONS as int {
                        Classification::BelowThreshold {
                            observed: count as i128,
                            threshold: DUPLICATE_MIN_DESTINATIONS as i128,
                        }
                    } else {
                        match validate_prefix_spec(
                            destinations,
                            destinations.len(),
                            evidence.primary_fingerprint,
                            period,
                        ) {
                            Err(reason) => Classification::NotAssessed(reason),
                            Ok(()) => {
                                match primary_prefix_spec(
                                    destinations,
                                    destinations.len(),
                                    evidence.primary_fingerprint,
                                    period,
                                ) {
                                    None => Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity),
                                    Some(primary_group) => {
                                        match incremental_prefix_spec(
                                            destinations,
                                            destinations.len(),
                                            primary_group,
                                            evidence.primary_fingerprint,
                                            period,
                                            0,
                                        ) {
                                            Err(reason) => Classification::NotAssessed(reason),
                                            Ok(quantity) => price_incremental_spec(quantity, rate),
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_mul_fits(left, right),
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
    result == matches_matching_spec(*d, fingerprint, period),
))]
fn matches_matching(d: &DestinationIngestion, fingerprint: i128, period: i128) -> bool {
    d.billed && d.source_fingerprint == fingerprint && d.period_day == period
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
        Some(r) => match checked_mul(quantity, r) {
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
        evidence.destinations.len(),
        fingerprint,
        period,
    ),
))]
fn count_matching(evidence: &DuplicateIngestionEvidence, fingerprint: i128, period: i128) -> usize {
    let mut count = 0_usize;
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= evidence.destinations.len(),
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
        if matches_matching(&evidence.destinations[index], fingerprint, period) {
            count = count + 1;
        }
        index = index + 1;
    }
    count
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == primary_prefix_spec(
        evidence.destinations@,
        evidence.destinations.len(),
        fingerprint,
        period,
    ),
))]
fn duplicate_primary_group(
    evidence: &DuplicateIngestionEvidence,
    fingerprint: i128,
    period: i128,
) -> Option<i128> {
    let mut current = None;
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= evidence.destinations.len(),
            current == primary_prefix_spec(
                evidence.destinations@,
                index as int,
                fingerprint,
                period,
            ),
        decreases evidence.destinations.len() - index,
    ))]
    while index < evidence.destinations.len() {
        let d = evidence.destinations[index];
        if matches_matching(&d, fingerprint, period) {
            current = Some(match current {
                None => d.group_id,
                Some(previous) => {
                    if d.group_id < previous {
                        d.group_id
                    } else {
                        previous
                    }
                }
            });
        }
        index = index + 1;
    }
    current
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
            index <= end,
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
        let d = evidence.destinations[index];
        if d.group_id == group_id && matches_matching(&d, fingerprint, period) {
            seen = true;
        }
        index = index + 1;
    }
    seen
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == validate_prefix_spec(
        evidence.destinations@,
        evidence.destinations.len(),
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
            index <= evidence.destinations.len(),
            validate_prefix_spec(
                evidence.destinations@,
                index as int,
                fingerprint,
                period,
            ) == result,
        decreases evidence.destinations.len() - index,
    ))]
    while index < evidence.destinations.len() {
        let d = evidence.destinations[index];
        if result.is_ok() && matches_matching(&d, fingerprint, period) {
            result =
                if duplicate_group_seen_before(evidence, index, fingerprint, period, d.group_id) {
                    Err(NotAssessedReason::DuplicateDestination)
                } else {
                    validate_destination(&d)
                };
        }
        index = index + 1;
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == incremental_prefix_spec(
        evidence.destinations@,
        evidence.destinations.len(),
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
            index <= evidence.destinations.len(),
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
        let d = evidence.destinations[index];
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
        index = index + 1;
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == debug_classify_spec(evidence, rate),
))]
fn debug_classify(evidence: DebugLogEvidence, rate: Option<i128>) -> Classification {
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
    if evidence.link_coverage != LinkCoverage::Complete {
        return Classification::NotAssessed(NotAssessedReason::MissingSourceLinkage);
    }
    let count = count_matching(evidence, evidence.primary_fingerprint, period);
    if !flux_core::duplicate_destination_threshold_met(count) {
        return Classification::BelowThreshold {
            observed: count as i128,
            threshold: DUPLICATE_MIN_DESTINATIONS as i128,
        };
    }
    if let Err(reason) = validate_duplicate_matching(evidence, evidence.primary_fingerprint, period)
    {
        return Classification::NotAssessed(reason);
    }
    let Some(primary_group) =
        duplicate_primary_group(evidence, evidence.primary_fingerprint, period)
    else {
        return Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity);
    };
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
    classify_with_rate(check, evidence, rate)
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == Classification::Priced { monthly_savings: 6 },
))]
fn verified_debug_age_31_example() -> Classification {
    classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(DebugLogEvidence {
            environment_tag: Some(EnvironmentTag::Debug),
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
    result == Classification::BelowThreshold { observed: 1, threshold: 2 },
))]
fn verified_one_destination_is_below_threshold() -> Classification {
    duplicate_classify(
        &DuplicateIngestionEvidence {
            primary_fingerprint: 7,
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
        },
        Some(4),
    )
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == Classification::Priced { monthly_savings: 4 },
))]
fn verified_two_destination_example() -> Classification {
    duplicate_classify(
        &DuplicateIngestionEvidence {
            primary_fingerprint: 7,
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
        },
        Some(4),
    )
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
        other => Err(other),
    }
}

/// A query-bound classifier result: callers cannot detach the amount from the
/// currency used to resolve and price its exact indexed item.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchQuoteOutcome {
    classification: Classification,
    currency: Currency,
}

#[cfg(not(inventory_verus))]
impl CloudWatchQuoteOutcome {
    pub const fn classification(self) -> Classification {
        self.classification
    }

    pub const fn currency(self) -> Currency {
        self.currency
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
    let (Ok(hour), Ok(minute), Ok(second)) = (hour, minute, second) else {
        return false;
    };
    let Ok(quote_time) = time::Time::from_hms(hour, minute, second) else {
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

/// Classify and price only against the exact indexed item selected by the
/// supplied regional SKU/dimension, currency, effective date and GB-Mo query.
/// `monthly_savings` uses the price model's ten-decimal scaled money units.
/// A failed, ambiguous or incompatible quote is explicit and never becomes a
/// zero-rate estimate.
#[cfg(not(inventory_verus))]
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
        Ok(quantity) => match quantity.checked_mul(10_000_000_000) {
            None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            Some(scaled_quantity) => {
                match UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(scaled_quantity))
                {
                    Err(_) => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                    Ok(usage) => match price_item_quantity(index, query, usage) {
                        Ok(priced) if cloudwatch_quote_binding_matches(index, query, &priced) => {
                            Classification::Priced {
                                monthly_savings: priced.priced().amount().scaled_units(),
                            }
                        }
                        Ok(_) | Err(_) => {
                            Classification::NotAssessed(NotAssessedReason::PriceUnavailable)
                        }
                    },
                }
            }
        },
    };
    CloudWatchQuoteOutcome {
        classification,
        currency: query.currency,
    }
}

/// Protection and retention state observed independently from classifier inputs.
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
    pub fn new(
        finding: FindingView<'a>,
        check: CheckId,
        evidence: CloudWatchEvidence,
        index: &PriceIndex,
        query: ItemRateQuery<'_>,
        cleanup_safety: CleanupSafety,
    ) -> Self {
        let outcome = classify_with_prices(check, evidence, index, query);
        let quote_matches_resource_region =
            query.region.as_str() == finding.resource().region.as_str();
        let quote_not_newer_than_finding = quote_is_not_newer_than_finding(query, finding);
        let finding_matches_check = finding.finding().rule_id() == finding_rule_id(check)
            && finding.resource().kind.as_str() == "AWS::Logs::LogGroup";
        let quote_matches_finding = if !finding_matches_check {
            Classification::NotEligible
        } else if !quote_matches_resource_region || !quote_not_newer_than_finding {
            match outcome.classification() {
                Classification::Priced { .. } => {
                    Classification::NotAssessed(NotAssessedReason::PriceUnavailable)
                }
                classification => classification,
            }
        } else {
            outcome.classification()
        };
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
        let amount = match classification {
            Classification::Priced { monthly_savings } => {
                Some(format_scaled_money(monthly_savings))
            }
            _ => None,
        };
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
pub struct CloudWatchSavingsInput<'a> {
    pub check: CheckId,
    pub evidence: CloudWatchEvidence,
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
    #[error("unable to allocate bounded savings candidates")]
    Allocation,
    #[error("CloudWatch evidence does not bind to exactly one current finding")]
    UnboundFinding,
    #[error("invalid savings recommendation: {0}")]
    Input(#[from] SavingsInputError),
    #[error("savings projection failed: {0}")]
    Projection(#[from] SavingsProjectionError),
}

/// Build and publish CloudWatch savings from deployed findings, evidence and a
/// query-bound price source. Each input is matched to a current finding by
/// rule ID, subject, and evidence source; missing or ambiguous bindings fail
/// closed to no partial report.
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
            finding.finding().stable_id() == input.finding_stable_id
                && finding.finding().rule_id() == finding_rule_id(input.check)
                && finding.finding().subject_key() == input.subject_key
                && finding.finding().evidence_source() == input.evidence_source
                && finding.resource().kind.as_str() == "AWS::Logs::LogGroup"
        });
        let Some(finding) = matches.next() else {
            return Err(CloudWatchSavingsError::UnboundFinding);
        };
        if matches.next().is_some() {
            return Err(CloudWatchSavingsError::UnboundFinding);
        }
        candidates.push(SavingsCandidate::new(
            finding,
            input.check,
            input.evidence.clone(),
            index,
            input.query,
            input.cleanup_safety,
        ));
    }
    encode_savings_candidates(view, safe_report, &candidates, currency, period)
}

/// Encode recommendations for current findings only, using the established
/// share-safe savings CSV projection. Repeated scoped resource/check outcomes must agree.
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
    if candidates.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(CloudWatchSavingsError::TooManyCandidates {
            actual: candidates.len(),
            max: MAX_SAVINGS_RECOMMENDATIONS,
        });
    }
    let output_currency =
        Currency::parse(currency).map_err(|_| SavingsInputError::InvalidCurrency)?;
    if output_currency != Currency::USD {
        return Err(CloudWatchSavingsError::CurrencyMismatch);
    }
    if candidates.iter().any(|candidate| {
        matches!(candidate.classification, Classification::Priced { .. })
            && candidate.currency != output_currency
    }) {
        return Err(CloudWatchSavingsError::CurrencyMismatch);
    }
    let mut seen: Vec<&SavingsCandidate<'data>> = Vec::new();
    let mut inputs: Vec<SavingsRecommendationInput<'data>> = Vec::new();
    seen.try_reserve_exact(candidates.len())
        .map_err(|_| CloudWatchSavingsError::Allocation)?;
    inputs
        .try_reserve_exact(candidates.len())
        .map_err(|_| CloudWatchSavingsError::Allocation)?;
    for candidate in candidates {
        if !is_current_finding(view, candidate.finding) {
            continue;
        }
        if let Some(previous) = seen.iter().find(|previous| {
            previous.check == candidate.check
                && previous.finding.finding().subject_key()
                    == candidate.finding.finding().subject_key()
                && previous.finding.resource() == candidate.finding.resource()
        }) {
            if previous.classification != candidate.classification
                || previous.amount != candidate.amount
                || previous.finding.stable_id() != candidate.finding.stable_id()
                || previous.finding.finding() != candidate.finding.finding()
                || previous.finding.rank() != candidate.finding.rank()
                || previous.finding.finding().period() != candidate.finding.finding().period()
                || previous.finding.finding().selected_provenance()
                    != candidate.finding.finding().selected_provenance()
            {
                return Err(CloudWatchSavingsError::ConflictingOutcome);
            }
            continue;
        }
        seen.push(candidate);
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
            _ => continue,
        };
        inputs.push(SavingsRecommendationInput::new(
            candidate.finding,
            amount,
            currency,
            period,
        )?);
    }
    Ok(encode_savings_csv(view, safe_report, &inputs)?)
}

#[cfg(not(inventory_verus))]
fn format_scaled_money(amount: i128) -> String {
    const SCALE: i128 = 10_000_000_000;
    let whole = amount / SCALE;
    let fraction = amount % SCALE;
    if fraction == 0 {
        return whole.to_string();
    }
    let fraction = format!("{:010}", fraction.abs());
    let fraction = fraction.trim_end_matches('0');
    format!("{whole}.{fraction}")
}
fn is_current_finding(view: &AssessmentView<'_>, candidate: FindingView<'_>) -> bool {
    view.findings().any(|current| {
        current.stable_id() == candidate.stable_id()
            && current.finding() == candidate.finding()
            && current.resource() == candidate.resource()
            && current.rank() == candidate.rank()
            && current.finding().period() == candidate.finding().period()
            && current.finding().selected_provenance() == candidate.finding().selected_provenance()
    })
}

#[cfg(test)]
#[path = "wcloudwatch02/tests.rs"]
mod tests;
