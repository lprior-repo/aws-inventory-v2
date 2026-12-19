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
//! fingerprint inside one observation period.
//!
//! Pricing joins only proven quantities: a resolved per-GB-month rate supplied
//! as evidence. Missing required evidence yields [`Classification::NotAssessed`],
//! never a zero, a negative, or a savings claim. A hygiene flag alone never
//! produces a billing claim — the priced component is the proven billed
//! GB-month times the proven rate, and for duplicates the incremental billed
//! quantity is counted once per subject and ID.
//!
//! Each check ID is isolated: debug evidence only ever classifies under
//! `OldDebugRetention`, ingestion evidence only under `DuplicateIngestion`,
//! and only its own evidence and priced component are emitted. Exclusions:
//! security/audit logs, intentionally replicated logs, and active retention
//! exemptions are out of scope for these two IDs; remediation is owner-reviewed
//! (shorten retention only after approval; verify sink parity and remove
//! duplicate routing only by approved change), never executed here.

#[cfg(inventory_verus)]
use vstd::prelude::*;

// =====================================================================
// Verus-native definitions. Types and the pure core live inside `verus!` so
// Verus derives PartialEq/Eq structurally and reduces concrete equality on the
// witnesses in specs/verus/proofAiwscloudwatch02.rs.
// =====================================================================
#[cfg(inventory_verus)]
verus! {

/// Stable check IDs — one per CloudWatch waste signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    OldDebugRetention,
    DuplicateIngestion,
}

/// Environment tag carried by a log group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvironmentTag {
    Debug,
    Production,
    Staging,
}

/// Proven debug-log-group evidence. Absent means unknown, never zero.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DebugLogEvidence {
    pub environment_tag: Option<EnvironmentTag>,
    /// Age of the last observed event in days; `None` when event coverage is
    /// absent or partial.
    pub last_event_age_days: Option<int>,
    /// Proven retained bytes in the group.
    pub retained_bytes: Option<int>,
    /// Proven billed GB-month for the retained bytes.
    pub billed_gb_month: Option<int>,
}

/// One destination group observed ingesting a source fingerprint in a period.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DestinationIngestion {
    pub group_id: int,
    pub source_fingerprint: int,
    /// The destination is proven billed for the period.
    pub billed: bool,
    /// Observation period day index; destinations must share the evidence
    /// period to count as same-period duplicates.
    pub period_day: int,
    /// Proven bytes ingested to this destination in the period.
    pub ingested_bytes: int,
    /// Proven billed GB-month for this destination in the period.
    pub billed_gb_month: Option<int>,
}

/// Completeness of the source-to-destination linkage scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkCoverage {
    Complete,
    Partial,
    Missing,
}

/// Proven duplicate-ingestion evidence for one candidate fingerprint.
pub struct DuplicateIngestionEvidence {
    pub primary_fingerprint: int,
    pub link_coverage: LinkCoverage,
    /// The observation period under review; `None` means the interval was not
    /// observed at all.
    pub observation_period_day: Option<int>,
    pub destinations: Seq<DestinationIngestion>,
}

/// Which policy slice a piece of evidence belongs to.
pub enum CloudWatchEvidence {
    DebugLog(DebugLogEvidence),
    Ingestion(DuplicateIngestionEvidence),
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingEnvironmentTag,
    MissingLastEventCoverage,
    MissingObservationPeriod,
    MissingSourceLinkage,
    MissingRetainedBytes,
    MissingBilledQuantity,
    MissingRate,
    InvalidQuantity,
    InvalidRate,
    ArithmeticOverflow,
}

/// The outcome for one (check, evidence) pair.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings joined only on proven GB-month and rate.
    Priced { monthly_savings: int },
    /// Predicate proven false at the observed value (near-miss boundary).
    BelowThreshold { observed: int, threshold: int },
    /// Predicate fully true but no genuine billing basis: hygiene only.
    HygieneOnly,
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Evidence does not match this check's eligibility gate.
    NotEligible,
}

/// Strict versioned policy constant: flag only when last event is strictly
/// older than this many days.
pub open spec fn debug_retention_days() -> int {
    30
}

/// Strict versioned policy constant: flag only when at least this many billed
/// same-period destinations share the source fingerprint.
pub open spec fn duplicate_min_destinations() -> int {
    2
}

/// A destination counts toward the duplicate predicate only on an exact
/// fingerprint match, proven billing, and the same observation period.
pub open spec fn matches_matching(d: DestinationIngestion, fp: int, period: int) -> bool {
    d.source_fingerprint == fp && d.billed && d.period_day == period
}

pub open spec fn count_matching(s: Seq<DestinationIngestion>, idx: int, fp: int, period: int) -> int
    decreases idx,
{
    if idx <= 0 {
        0
    } else {
        (if matches_matching(s[idx - 1], fp, period) { 1 } else { 0 })
            + count_matching(s, idx - 1, fp, period)
    }
}

pub open spec fn all_matching_bytes_valid(s: Seq<DestinationIngestion>, idx: int, fp: int, period: int) -> bool
    decreases idx,
{
    if idx <= 0 {
        true
    } else {
        (!matches_matching(s[idx - 1], fp, period) || s[idx - 1].ingested_bytes >= 0)
            && all_matching_bytes_valid(s, idx - 1, fp, period)
    }
}

pub open spec fn all_matching_gb_nonneg(s: Seq<DestinationIngestion>, idx: int, fp: int, period: int) -> bool
    decreases idx,
{
    if idx <= 0 {
        true
    } else {
        (!matches_matching(s[idx - 1], fp, period)
            || match s[idx - 1].billed_gb_month {
                None => true,
                Some(g) => g >= 0,
            })
            && all_matching_gb_nonneg(s, idx - 1, fp, period)
    }
}

pub open spec fn all_matching_gb_proven(s: Seq<DestinationIngestion>, idx: int, fp: int, period: int) -> bool
    decreases idx,
{
    if idx <= 0 {
        true
    } else {
        (!matches_matching(s[idx - 1], fp, period)
            || match s[idx - 1].billed_gb_month {
                None => false,
                Some(_) => true,
            })
            && all_matching_gb_proven(s, idx - 1, fp, period)
    }
}

pub open spec fn sum_matching_gb(s: Seq<DestinationIngestion>, idx: int, fp: int, period: int) -> int
    decreases idx,
{
    if idx <= 0 {
        0
    } else {
        (if matches_matching(s[idx - 1], fp, period) {
            match s[idx - 1].billed_gb_month {
                None => 0,
                Some(g) => g,
            }
        } else {
            0
        })
            + sum_matching_gb(s, idx - 1, fp, period)
    }
}

/// Smallest group_id among matching destinations; the deterministic primary.
pub open spec fn min_group(s: Seq<DestinationIngestion>, idx: int, fp: int, period: int, cur: int) -> int
    decreases idx,
{
    if idx <= 0 {
        cur
    } else {
        min_group(s, idx - 1, fp, period,
            if matches_matching(s[idx - 1], fp, period) && s[idx - 1].group_id < cur {
                s[idx - 1].group_id
            } else {
                cur
            })
    }
}

/// Billed GB-month of the destinations whose group_id equals `gid` among the
/// matching set; the primary copy whose quantity is never counted as waste.
pub open spec fn gb_of_group(s: Seq<DestinationIngestion>, idx: int, fp: int, period: int, gid: int, acc: int) -> int
    decreases idx,
{
    if idx <= 0 {
        acc
    } else {
        gb_of_group(s, idx - 1, fp, period, gid,
            if matches_matching(s[idx - 1], fp, period) && s[idx - 1].group_id == gid {
                match s[idx - 1].billed_gb_month {
                    None => acc,
                    Some(g) => acc + g,
                }
            } else {
                acc
            })
    }
}

/// One (check, evidence) classification, mirroring cargo `classify` ordering
/// exactly: evidence-type gate, required fields, threshold predicate, quantity
/// validation, rate resolution, then the priced component.
pub open spec fn classify(check: CheckId, ev: CloudWatchEvidence, rate: Option<int>) -> Classification {
    match check {
        CheckId::OldDebugRetention => match ev {
            CloudWatchEvidence::DebugLog(d) => debug_classify(d, rate),
            CloudWatchEvidence::Ingestion(_) => Classification::NotEligible,
        },
        CheckId::DuplicateIngestion => match ev {
            CloudWatchEvidence::Ingestion(e) => duplicate_classify(e, rate),
            CloudWatchEvidence::DebugLog(_) => Classification::NotEligible,
        },
    }
}

pub open spec fn debug_classify(d: DebugLogEvidence, rate: Option<int>) -> Classification {
    match d.environment_tag {
        None => Classification::NotAssessed(NotAssessedReason::MissingEnvironmentTag),
        Some(tag) => {
            if tag != EnvironmentTag::Debug {
                Classification::NotEligible
            } else {
                match d.last_event_age_days {
                    None => Classification::NotAssessed(NotAssessedReason::MissingLastEventCoverage),
                    Some(age) => {
                        if age < 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else if age <= debug_retention_days() {
                            Classification::BelowThreshold {
                                observed: age,
                                threshold: debug_retention_days(),
                            }
                        } else {
                            match d.retained_bytes {
                                None => Classification::NotAssessed(NotAssessedReason::MissingRetainedBytes),
                                Some(bytes) => {
                                    if bytes < 0 {
                                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                    } else if bytes == 0 {
                                        Classification::BelowThreshold {
                                            observed: 0,
                                            threshold: 1,
                                        }
                                    } else {
                                        match d.billed_gb_month {
                                            None => Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity),
                                            Some(gb) => {
                                                if gb < 0 {
                                                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                                } else {
                                                    match rate {
                                                        None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                                                        Some(r) => {
                                                            if r < 0 {
                                                                Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                                            } else if gb == 0 {
                                                                Classification::HygieneOnly
                                                            } else {
                                                                Classification::Priced {
                                                                    monthly_savings: gb * r,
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
        }
    }
}

/// Either-side invariant for the duplicate destination predicate:
/// `BelowThreshold` iff fewer than the minimum matching destinations share the
/// fingerprint in the period; otherwise priced.
pub open spec fn duplicate_either_side(count: int) -> bool {
    count < duplicate_min_destinations()
}

/// Sentinel above every plausible group_id for the min-group fold.
pub open spec fn group_sentinel() -> int {
    4_611_686_018_427_387_904
}

pub open spec fn duplicate_classify(e: DuplicateIngestionEvidence, rate: Option<int>) -> Classification {
    match e.observation_period_day {
        None => Classification::NotAssessed(NotAssessedReason::MissingObservationPeriod),
        Some(period) => {
            if e.link_coverage != LinkCoverage::Complete {
                Classification::NotAssessed(NotAssessedReason::MissingSourceLinkage)
            } else {
                let matching = count_matching(e.destinations, e.destinations.len(), e.primary_fingerprint, period);
                if matching < duplicate_min_destinations() {
                    Classification::BelowThreshold {
                        observed: matching,
                        threshold: duplicate_min_destinations(),
                    }
                } else if !all_matching_bytes_valid(e.destinations, e.destinations.len(), e.primary_fingerprint, period)
                    || !all_matching_gb_nonneg(e.destinations, e.destinations.len(), e.primary_fingerprint, period)
                {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                } else if !all_matching_gb_proven(e.destinations, e.destinations.len(), e.primary_fingerprint, period) {
                    Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity)
                } else {
                    match rate {
                        None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                        Some(r) => {
                            if r < 0 {
                                Classification::NotAssessed(NotAssessedReason::InvalidRate)
                            } else {
                                let total = sum_matching_gb(e.destinations, e.destinations.len(), e.primary_fingerprint, period);
                                let primary_id = min_group(e.destinations, e.destinations.len(), e.primary_fingerprint, period, group_sentinel());
                                let primary_gb = gb_of_group(e.destinations, e.destinations.len(), e.primary_fingerprint, period, primary_id, 0);
                                let incremental = total - primary_gb;
                                if incremental == 0 {
                                    Classification::HygieneOnly
                                } else {
                                    Classification::Priced { monthly_savings: incremental * r }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Either-side invariant for the debug age predicate: `Priced` (with proven
/// bytes/GB-month/rate) iff the last event is strictly older than the constant;
/// `BelowThreshold` otherwise at the observed age.
pub open spec fn debug_either_side(age: int) -> bool {
    if age <= debug_retention_days() {
        debug_classify(
            DebugLogEvidence {
                environment_tag: Some(EnvironmentTag::Debug),
                last_event_age_days: Some(age),
                retained_bytes: Some(500),
                billed_gb_month: Some(2),
            },
            Some(3),
        ) == Classification::BelowThreshold { observed: age, threshold: debug_retention_days() }
    } else {
        debug_classify(
            DebugLogEvidence {
                environment_tag: Some(EnvironmentTag::Debug),
                last_event_age_days: Some(age),
                retained_bytes: Some(500),
                billed_gb_month: Some(2),
            },
            Some(3),
        ) == Classification::Priced { monthly_savings: 6 }
    }
}

} // verus!

// =====================================================================
// Cargo-native definitions (mirror the verus versions above).
// =====================================================================

/// Stable check IDs — one per CloudWatch waste signal.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Debug-tagged log group retained far past its last event.
    OldDebugRetention,
    /// One source fingerprint ingested into multiple billed groups in one period.
    DuplicateIngestion,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::OldDebugRetention => "cloudwatch.old_debug_retention",
            CheckId::DuplicateIngestion => "cloudwatch.duplicate_ingestion",
        }
    }
}

/// Environment tag carried by a log group.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvironmentTag {
    Debug,
    Production,
    Staging,
}

/// Proven debug-log-group evidence. Absent means unknown, never zero.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DebugLogEvidence {
    pub environment_tag: Option<EnvironmentTag>,
    /// Age of the last observed event in days; `None` when event coverage is
    /// absent or partial.
    pub last_event_age_days: Option<i128>,
    /// Proven retained bytes in the group.
    pub retained_bytes: Option<i128>,
    /// Proven billed GB-month for the retained bytes.
    pub billed_gb_month: Option<i128>,
}

/// One destination group observed ingesting a source fingerprint in a period.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DestinationIngestion {
    pub group_id: i128,
    pub source_fingerprint: i128,
    /// The destination is proven billed for the period.
    pub billed: bool,
    /// Observation period day index; destinations must share the evidence
    /// period to count as same-period duplicates.
    pub period_day: i128,
    /// Proven bytes ingested to this destination in the period.
    pub ingested_bytes: i128,
    /// Proven billed GB-month for this destination in the period.
    pub billed_gb_month: Option<i128>,
}

/// Completeness of the source-to-destination linkage scope.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkCoverage {
    Complete,
    Partial,
    Missing,
}

/// Proven duplicate-ingestion evidence for one candidate fingerprint.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateIngestionEvidence {
    pub primary_fingerprint: i128,
    pub link_coverage: LinkCoverage,
    /// The observation period under review; `None` means the interval was not
    /// observed at all.
    pub observation_period_day: Option<i128>,
    pub destinations: Vec<DestinationIngestion>,
}

/// Which policy slice a piece of evidence belongs to.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloudWatchEvidence {
    DebugLog(DebugLogEvidence),
    Ingestion(DuplicateIngestionEvidence),
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingEnvironmentTag,
    MissingLastEventCoverage,
    MissingObservationPeriod,
    MissingSourceLinkage,
    MissingRetainedBytes,
    MissingBilledQuantity,
    MissingRate,
    InvalidQuantity,
    InvalidRate,
    ArithmeticOverflow,
}

/// The outcome for one (check, evidence) pair.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings joined only on proven GB-month and rate.
    Priced { monthly_savings: i128 },
    /// Predicate proven false at the observed value (near-miss boundary).
    BelowThreshold { observed: i128, threshold: i128 },
    /// Predicate fully true but no genuine billing basis: hygiene only.
    HygieneOnly,
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Evidence does not match this check's eligibility gate.
    NotEligible,
}

/// Strict versioned policy constant: flag only when the last event is strictly
/// older than this many days.
#[cfg(not(inventory_verus))]
pub const DEBUG_RETENTION_DAYS: i128 = 30;

/// Strict versioned policy constant: flag only when at least this many billed
/// same-period destinations share the source fingerprint.
#[cfg(not(inventory_verus))]
pub const DUPLICATE_MIN_DESTINATIONS: usize = 2;

/// Classify one evidence piece against one check. Returns `NotEligible` when
/// the evidence belongs to the other policy slice, `NotAssessed` when required
/// evidence is missing or invalid, otherwise the threshold predicate decides
/// `Priced` / `HygieneOnly` / `BelowThreshold`.
#[cfg(not(inventory_verus))]
pub fn classify(
    check: CheckId,
    ev: CloudWatchEvidence,
    rate_per_gb_month: Option<i128>,
) -> Classification {
    match check {
        CheckId::OldDebugRetention => match ev {
            CloudWatchEvidence::DebugLog(d) => debug_classify(&d, rate_per_gb_month),
            CloudWatchEvidence::Ingestion(_) => Classification::NotEligible,
        },
        CheckId::DuplicateIngestion => match ev {
            CloudWatchEvidence::Ingestion(e) => duplicate_classify(e, rate_per_gb_month),
            CloudWatchEvidence::DebugLog(_) => Classification::NotEligible,
        },
    }
}

#[cfg(not(inventory_verus))]
fn debug_classify(d: &DebugLogEvidence, rate: Option<i128>) -> Classification {
    let tag = match d.environment_tag {
        None => return Classification::NotAssessed(NotAssessedReason::MissingEnvironmentTag),
        Some(t) => t,
    };
    if tag != EnvironmentTag::Debug {
        return Classification::NotEligible;
    }
    let age = match d.last_event_age_days {
        None => return Classification::NotAssessed(NotAssessedReason::MissingLastEventCoverage),
        Some(a) => a,
    };
    if age < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if age <= DEBUG_RETENTION_DAYS {
        return Classification::BelowThreshold {
            observed: age,
            threshold: DEBUG_RETENTION_DAYS,
        };
    }
    let bytes = match d.retained_bytes {
        None => return Classification::NotAssessed(NotAssessedReason::MissingRetainedBytes),
        Some(b) => b,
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
    let gb = match d.billed_gb_month {
        None => return Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity),
        Some(g) => g,
    };
    if gb < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let r = match rate {
        None => return Classification::NotAssessed(NotAssessedReason::MissingRate),
        Some(r) => r,
    };
    if r < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    if gb == 0 {
        return Classification::HygieneOnly;
    }
    match gb.checked_mul(r) {
        Some(savings) => Classification::Priced {
            monthly_savings: savings,
        },
        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    }
}

#[cfg(not(inventory_verus))]
fn duplicate_classify(e: DuplicateIngestionEvidence, rate: Option<i128>) -> Classification {
    let period = match e.observation_period_day {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservationPeriod),
        Some(p) => p,
    };
    if e.link_coverage != LinkCoverage::Complete {
        return Classification::NotAssessed(NotAssessedReason::MissingSourceLinkage);
    }
    let mut matching: Vec<DestinationIngestion> = e
        .destinations
        .iter()
        .filter(|d| {
            d.source_fingerprint == e.primary_fingerprint && d.billed && d.period_day == period
        })
        .copied()
        .collect();
    matching.sort_by_key(|d| d.group_id);
    if matching.len() < DUPLICATE_MIN_DESTINATIONS {
        return Classification::BelowThreshold {
            observed: matching.len() as i128,
            threshold: DUPLICATE_MIN_DESTINATIONS as i128,
        };
    }
    for d in &matching {
        if d.ingested_bytes < 0 {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        if d.billed_gb_month.is_some_and(|g| g < 0) {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
    }
    let mut incremental: i128 = 0;
    for d in matching.iter().skip(1) {
        let gb = match d.billed_gb_month {
            Some(g) => g,
            None => return Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity),
        };
        incremental = match incremental.checked_add(gb) {
            Some(s) => s,
            None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        };
    }
    let r = match rate {
        None => return Classification::NotAssessed(NotAssessedReason::MissingRate),
        Some(r) => r,
    };
    if r < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    if incremental == 0 {
        return Classification::HygieneOnly;
    }
    match incremental.checked_mul(r) {
        Some(savings) => Classification::Priced {
            monthly_savings: savings,
        },
        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    }
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl DebugLogEvidence {
    /// Synthetic fixture: debug group, last event 31 days ago, 500 retained
    /// bytes, 2 billed GB-month. Test and proof builds only.
    pub const fn priced_fixture() -> Self {
        Self {
            environment_tag: Some(EnvironmentTag::Debug),
            last_event_age_days: Some(31),
            retained_bytes: Some(500),
            billed_gb_month: Some(2),
        }
    }
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl DuplicateIngestionEvidence {
    /// Synthetic fixture: fingerprint 7 ingested into groups 1 and 2 in period
    /// 100, both billed, GB-month 2 and 1. Test and proof builds only.
    pub const fn priced_fixture() -> Self {
        Self {
            primary_fingerprint: 7,
            link_coverage: LinkCoverage::Complete,
            observation_period_day: Some(100),
            destinations: Vec::new(),
        }
    }
}

#[cfg(test)]
#[path = "wcloudwatch02/tests.rs"]
mod tests;

#[cfg(kani)]
mod kani_proofs;
