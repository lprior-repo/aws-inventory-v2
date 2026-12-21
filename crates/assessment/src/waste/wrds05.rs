//! wrds05 — RDS storage-hygiene waste checks: excess throughput and underused
//! storage. Pure, deterministic, table-driven; no I/O. Mirrors the webs02
//! slice: pricing is joined only on proven quantities supplied as resolved
//! monthly rates; a missing rate yields [`Classification::NotAssessed`], never
//! a zero, a negative, or a savings claim. Each check ID is isolated: a
//! database only ever matches the check whose hygiene condition it actually
//! satisfies, and only its own evidence and priced component are emitted.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
use crate::prices::p01::{Currency, PriceDate, Unit};
#[cfg(not(inventory_verus))]
use crate::prices::p02::PriceIndex;

// =====================================================================
// Verus-native definitions. Types and the pure core live inside `verus!` so
// Verus derives PartialEq/Eq structurally and reduces concrete equality on the
// witnesses in specs/verus/proofAiwrds05.rs.
// =====================================================================
#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExcessThroughput,
    UnderusedStorage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DbKind {
    /// Provisioned IOPS/throughput classes (io1, io2) that expose a
    /// provisioned throughput quantity.
    ProvisionedThroughput,
    /// gp2-style classes with allocated storage and no separately-provisioned
    /// throughput quantity.
    GeneralPurpose,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DbEvidence {
    pub db_kind: DbKind,
    /// Allocated storage in whole GiB (AWS source: `AllocatedStorage`).
    pub allocated_gib: i128,
    /// Provisioned throughput MB/s when separately proven; `None` when not
    /// observed. Unknown, never zero.
    pub provisioned_throughput_mbps: Option<i128>,
    /// Peak observed throughput use in MB/s across the lookback window.
    /// Required to prove excess provisioned capacity.
    pub observed_peak_throughput_mbps: Option<i128>,
    /// Observed peak utilization percent of the monitored metric over the
    /// lookback window; `None` when not observed. Unknown, never zero.
    pub observed_peak_utilization_percent: Option<i128>,
    /// The observation set is scoped to this deployed database and its account
    /// and region, not aggregated dependency or fleet data.
    pub dependency_scope_proven: bool,
    /// Lookback window length in hours the observations cover; `None` when
    /// not proven. Unknown, never zero.
    pub lookback_hours: Option<i128>,
}

/// Resolved monthly rates for this slice's priced components. `None` means the
/// rate was not resolved — that database is not-assessed for the affected
/// check rather than priced at a guess.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rates {
    /// Monthly cost per GiB-month of provisioned storage (USD micros).
    pub storage_per_gib_month: Option<i128>,
    /// Monthly cost per MB/s-month of provisioned throughput (USD micros).
    pub throughput_per_mbps_month: Option<i128>,
}

/// Storage utilizations below this percent over the full lookback make the
/// database underused; at or above it the storage is earning its cost.
pub const UNDERUSED_STORAGE_PERCENT: i128 = 10;
/// Minimum complete observation interval used by both RDS policies.
pub const REQUIRED_LOOKBACK_HOURS: i128 = 720;
/// Throughput observations above this MB/s over the lookback prove the
/// provisioned throughput is being used; at or below it the headroom is excess.
pub const EXCESS_THROUGHPUT_CEILING_MBPS: i128 = 8;
/// Storage must be at least this GiB before the underused-storage check
/// considers it: smaller databases cannot be downsized usefully.
pub const MINIMUM_DOWNSIZE_GIB: i128 = 100;
/// A downsized configuration still needs at least this many GiB of headroom.
pub const DOWNSIZE_HEADROOM_GIB: i128 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// A proven quantity (GiB, MB/s, percent, hours) is negative or a
    /// percent exceeds 100.
    InvalidQuantity,
    /// A resolved per-unit rate is negative.
    InvalidRate,
    /// The storage per-GiB-month rate was not resolved.
    MissingStorageRate,
    /// The per-MB/s-month throughput rate was not resolved.
    MissingThroughputRate,
    /// Provisioned throughput was needed but not observed.
    MissingProvisionedThroughput,
    /// Utilization observations were needed but not observed.
    MissingObservation,
    /// The lookback interval was needed but not proven.
    MissingLookback,
    /// The evidence is not scoped to this deployed database.
    MissingDependencyScope,
    /// Throughput use observations were needed but not observed.
    MissingThroughputObservation,
    /// The observation interval is shorter than the policy minimum.
    InsufficientLookback,
    /// Duplicate records for a resource/check disagree; no result is priced.
    DuplicateEvidence,
    /// A required multiply/add/subtract would overflow i128.
    ArithmeticOverflow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings for the check's proven component.
    Priced { monthly_savings: int },
    /// The quantity was computed but does not meet the flag threshold.
    BelowThreshold { delta: int },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Database class does not match this check's eligibility.
    NotEligible,
}

/// All rates resolved — mirrors cargo `Rates::fully_proven`.
pub open spec fn rates_all() -> Rates {
    Rates {
        storage_per_gib_month: Some(1),
        throughput_per_mbps_month: Some(2),
    }
}

pub open spec fn rates_none() -> Rates {
    Rates {
        storage_per_gib_month: None,
        throughput_per_mbps_month: None,
    }
}

/// `None` or a non-negative value.
pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

/// Mirrors cargo `validate_quantities`.
pub open spec fn quantities_valid(db: DbEvidence) -> bool {
    db.allocated_gib >= 0 && opt_nonneg(db.provisioned_throughput_mbps)
        && opt_nonneg(db.observed_peak_throughput_mbps)
        && opt_nonneg(db.observed_peak_utilization_percent)
        && match db.observed_peak_utilization_percent {
            Some(p) => p <= 100,
            None => true,
        }
        && opt_nonneg(db.lookback_hours)
}

/// The single threshold decision: a strictly positive delta at or above the
/// threshold flags; anything else does not.
pub open spec fn threshold_classification(delta: int, threshold: int) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// Excess-throughput monthly cost: throughput above the observed-use ceiling
/// is excess. All quantities are validated before this runs.
pub open spec fn excess_throughput_delta(db: DbEvidence, rate: int) -> int {
    let provisioned = db.provisioned_throughput_mbps.unwrap_or(0);
    let observed = db.observed_peak_throughput_mbps.unwrap_or(0);
    let baseline = if observed > provisioned {
        observed
    } else {
        EXCESS_THROUGHPUT_CEILING_MBPS
    };
    (provisioned - baseline) * rate
}

/// Underused-storage monthly cost of the downsized allocation: the smallest
/// useful allocation is the observed peak plus the downsizing headroom, never
/// below the minimum; the delta is the current allocation minus it, priced at
/// the storage rate. All quantities are validated before this runs.
pub open spec fn underused_storage_delta(db: DbEvidence, rate: int) -> int {
    let peak = db.observed_peak_utilization_percent.unwrap_or(0) * db.allocated_gib / 100;
    let target = if peak + DOWNSIZE_HEADROOM_GIB < MINIMUM_DOWNSIZE_GIB {
        MINIMUM_DOWNSIZE_GIB
    } else {
        peak + DOWNSIZE_HEADROOM_GIB
    };
    (db.allocated_gib - target) * rate
}

/// Eligibility gate per check: excess throughput needs a provisioned
/// throughput class; underused storage needs a general-purpose class of at
/// least the downsizing minimum. Missing quantities remain not-assessed.
pub open spec fn eligible(check: CheckId, db: DbEvidence) -> bool {
    match check {
        CheckId::ExcessThroughput => db.db_kind == DbKind::ProvisionedThroughput,
        CheckId::UnderusedStorage => {
            db.db_kind == DbKind::GeneralPurpose
                && db.allocated_gib >= MINIMUM_DOWNSIZE_GIB
        }
    }
}

/// One (check, db) classification, mirroring cargo `classify` ordering exactly:
/// eligibility, evidence validity and policy boundaries precede pricing.
pub open spec fn classify(
    check: CheckId,
    db: DbEvidence,
    rates: Rates,
    threshold: int,
) -> Classification {
    if !eligible(check, db) {
        Classification::NotEligible
    } else if !db.dependency_scope_proven {
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    } else if !quantities_valid(db) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if db.lookback_hours.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    } else if db.lookback_hours.unwrap_or(0) < REQUIRED_LOOKBACK_HOURS {
        Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
    } else if match check {
        CheckId::ExcessThroughput => rates.throughput_per_mbps_month.is_some_and(|rate| rate < 0),
        CheckId::UnderusedStorage => rates.storage_per_gib_month.is_some_and(|rate| rate < 0),
    } {
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    } else {
        match check {
            CheckId::ExcessThroughput => {
                let Some(throughput) = db.provisioned_throughput_mbps else {
                    return Classification::NotAssessed(
                        NotAssessedReason::MissingProvisionedThroughput);
                };
                let Some(observed) = db.observed_peak_throughput_mbps else {
                    return Classification::NotAssessed(NotAssessedReason::MissingThroughputObservation);
                };
                let Some(rate) = rates.throughput_per_mbps_month else {
                    return Classification::NotAssessed(NotAssessedReason::MissingThroughputRate);
                };
                if rate < 0 {
                    return Classification::NotAssessed(NotAssessedReason::InvalidRate);
                }
                if throughput <= EXCESS_THROUGHPUT_CEILING_MBPS
                    || observed > EXCESS_THROUGHPUT_CEILING_MBPS
                    || observed > throughput
                {
                    return Classification::NotEligible;
                }
                let Some(excess) = throughput.checked_sub(EXCESS_THROUGHPUT_CEILING_MBPS) else {
                    return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
                };
                if excess == 0 {
                    return Classification::NotEligible;
                }
                match excess.checked_mul(rate) {
                    None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    Some(delta) => threshold_classification(delta, threshold),
                }
            }
            CheckId::UnderusedStorage => {
                let Some(peak) = db.observed_peak_utilization_percent else {
                    return Classification::NotAssessed(NotAssessedReason::MissingObservation);
                };
                let Some(rate) = rates.storage_per_gib_month else {
                    return Classification::NotAssessed(NotAssessedReason::MissingStorageRate);
                };
                if rate < 0 {
                    return Classification::NotAssessed(NotAssessedReason::InvalidRate);
                }
                if peak >= UNDERUSED_STORAGE_PERCENT {
                    return Classification::NotEligible;
                }
                let target = underused_target_gib(db);
                let gib_delta = db.allocated_gib - target;
                if gib_delta <= 0 {
                    return Classification::NotEligible;
                }
                match gib_delta.checked_mul(rate) {
                    None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    Some(delta) => threshold_classification(delta, threshold),
                }
            }
        }
    }
}

/// Smallest useful downsized allocation in GiB: observed peak storage plus the
/// headroom, floored at the minimum. The observed peak scales the current
/// allocation by the proven utilization percent.
pub open spec fn underused_target_gib(db: DbEvidence) -> int {
    let peak = db.observed_peak_utilization_percent.unwrap_or(0) * db.allocated_gib / 100;
    let candidate = peak + DOWNSIZE_HEADROOM_GIB;
    if candidate < MINIMUM_DOWNSIZE_GIB { MINIMUM_DOWNSIZE_GIB } else { candidate }
}

/// The either-side invariant holds for every delta/threshold pair: a Priced result
/// always has positive savings >= threshold and equals the delta; a
/// BelowThreshold result always has delta < threshold or a non-positive delta.
pub open spec fn either_side(delta: int, threshold: int) -> bool {
    match threshold_classification(delta, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == delta && delta > 0 && delta >= threshold
        }
        Classification::BelowThreshold { delta: d } => {
            d == delta && (delta <= 0 || delta < threshold)
        }
        _ => false,
    }
}

} // verus!

// =====================================================================
// Cargo-native definitions (mirror the verus versions above).
// =====================================================================

/// Stable check IDs — one per RDS hygiene policy. Never renumbered.
/// Assessment rules use 720-hour observations scoped to one deployed RDS instance.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Provisioned throughput whose proven observations stay at or below the
    /// use ceiling: the provisioned MB/s beyond observed need is excess.
    ExcessThroughput,
    /// Allocated storage whose proven observations stay below the utilization
    /// floor over the full lookback: the allocation can be downsized.
    UnderusedStorage,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ExcessThroughput => "wrds05.excess_throughput",
            CheckId::UnderusedStorage => "wrds05.underused_storage",
        }
    }

    /// Finding rule ID for the report boundary; matches `as_str` bytes.
    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::ExcessThroughput => b"wrds05.excess_throughput",
            CheckId::UnderusedStorage => b"wrds05.underused_storage",
        }
    }
}

/// The check whose finding rule ID exactly matches; `None` otherwise.
#[cfg(not(inventory_verus))]
pub fn check_from_finding_rule(rule_id: &[u8]) -> Option<CheckId> {
    match rule_id {
        b"wrds05.excess_throughput" => Some(CheckId::ExcessThroughput),
        b"wrds05.underused_storage" => Some(CheckId::UnderusedStorage),
        _ => None,
    }
}

/// RDS database classes this slice distinguishes.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DbKind {
    /// Provisioned IOPS/throughput classes (io1, io2) that expose a
    /// provisioned throughput quantity.
    ProvisionedThroughput,
    /// gp2-style classes with allocated storage and no separately-provisioned
    /// throughput quantity.
    GeneralPurpose,
}

/// Proven per-database evidence. All quantities are proven; absent means
/// unknown, never zero. AWS source units: `AllocatedStorage` in whole GiB,
/// provisioned throughput MB/s, monitored metric peak utilization percent
/// over the stated lookback window.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DbEvidence {
    pub db_kind: DbKind,
    /// Allocated storage in whole GiB (AWS source: `AllocatedStorage`).
    pub allocated_gib: i128,
    /// Provisioned throughput MB/s when separately proven; `None` when not
    /// observed. Unknown, never zero.
    pub provisioned_throughput_mbps: Option<i128>,
    /// Peak observed throughput use in MB/s across the lookback window.
    /// Required to prove excess provisioned capacity.
    pub observed_peak_throughput_mbps: Option<i128>,
    /// Observed peak utilization percent of the monitored metric over the
    /// lookback window; `None` when not observed. Unknown, never zero.
    pub observed_peak_utilization_percent: Option<i128>,
    /// The observation set is scoped to this deployed database and its account
    /// and region, not aggregated dependency or fleet data.
    pub dependency_scope_proven: bool,
    /// Lookback window length in hours the observations cover; `None` when
    /// not proven. Unknown, never zero.
    pub lookback_hours: Option<i128>,
}

/// Resolved monthly rates for this slice's priced components. Rates are
/// constructed from an exact scoped `PriceIndex` offer; `None` means no
/// eligible rate was resolved and the finding remains not-assessed.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rates {
    /// Monthly cost per GiB-month of provisioned storage in USD micros.
    storage_per_gib_month: Option<i128>,
    /// Monthly cost per MB/s-month of provisioned throughput in USD micros.
    throughput_per_mbps_month: Option<i128>,
    storage_authority: Option<consumer::RateAuthority>,
    throughput_authority: Option<consumer::RateAuthority>,
}

#[cfg(not(inventory_verus))]
impl Rates {
    /// Unpriced production rates; only `from_price_index` can establish
    /// production pricing authority. Classifier tests use a test-only fixture.
    pub const fn unresolved() -> Self {
        Self {
            storage_per_gib_month: None,
            throughput_per_mbps_month: None,
            storage_authority: None,
            throughput_authority: None,
        }
    }

    /// Resolved per-unit price in USD micros, if authority has been proven.
    pub const fn rate(&self, check: CheckId) -> Option<i128> {
        match check {
            CheckId::ExcessThroughput => self.throughput_per_mbps_month,
            CheckId::UnderusedStorage => self.storage_per_gib_month,
        }
    }

    /// Published-price provenance for the component, if resolved exactly.
    pub const fn authority(&self, check: CheckId) -> Option<consumer::RateAuthority> {
        match check {
            CheckId::ExcessThroughput => self.throughput_authority,
            CheckId::UnderusedStorage => self.storage_authority,
        }
    }
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl Rates {
    /// Synthetic core-classifier rates; unavailable to production callers.
    pub const fn fully_proven() -> Self {
        Self {
            storage_per_gib_month: Some(1),
            throughput_per_mbps_month: Some(2),
            storage_authority: None,
            throughput_authority: None,
        }
    }
}

#[cfg(not(inventory_verus))]
impl Rates {
    /// Resolve prices from the shared validated AWS price index for production
    /// savings projection. No caller-supplied amount or currency is accepted.
    pub fn from_price_index(
        index: &PriceIndex,
        throughput: Option<consumer::RateSpecification<'_>>,
        storage: Option<consumer::RateSpecification<'_>>,
    ) -> Self {
        consumer::Rates::from_price_index(index, throughput, storage)
    }
}

/// Storage utilizations below this percent over the full lookback make the
/// database underused; at or above it the storage is earning its cost.
#[cfg(not(inventory_verus))]
pub const UNDERUSED_STORAGE_PERCENT: i128 = 10;
/// Minimum complete observation interval used by both RDS policies.
#[cfg(not(inventory_verus))]
pub const REQUIRED_LOOKBACK_HOURS: i128 = 720;
/// Throughput observations above this MB/s over the lookback prove the
/// provisioned throughput is being used; at or below it the headroom is excess.
#[cfg(not(inventory_verus))]
pub const EXCESS_THROUGHPUT_CEILING_MBPS: i128 = 8;
/// Storage must be at least this GiB before the underused-storage check
/// considers it: smaller databases cannot be downsized usefully.
#[cfg(not(inventory_verus))]
pub const MINIMUM_DOWNSIZE_GIB: i128 = 100;
/// A downsized configuration still needs at least this many GiB of headroom.
#[cfg(not(inventory_verus))]
pub const DOWNSIZE_HEADROOM_GIB: i128 = 20;

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// A proven quantity (GiB, MB/s, percent, hours) is negative or a
    /// percent exceeds 100.
    InvalidQuantity,
    /// A resolved per-unit rate is negative.
    InvalidRate,
    /// The storage per-GiB-month rate was not resolved.
    MissingStorageRate,
    /// The per-MB/s-month throughput rate was not resolved.
    MissingThroughputRate,
    /// Provisioned throughput was needed but not observed.
    MissingProvisionedThroughput,
    /// Utilization observations were needed but not observed.
    MissingObservation,
    /// The lookback interval was needed but not proven.
    MissingLookback,
    /// The evidence is not scoped to this deployed database.
    MissingDependencyScope,
    /// Throughput use observations were needed but not observed.
    MissingThroughputObservation,
    /// The observation interval is shorter than the policy minimum.
    InsufficientLookback,
    /// Duplicate records for a resource/check disagree; no result is priced.
    DuplicateEvidence,
    /// A required multiply/add/subtract would overflow i128.
    ArithmeticOverflow,
}

/// The outcome for one (check, db) pair.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings for the check's proven component.
    Priced { monthly_savings: i128 },
    /// The quantity was computed but does not meet the flag threshold.
    BelowThreshold { delta: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Database class does not match this check's eligibility.
    NotEligible,
}

/// The single threshold decision: a strictly positive delta at or above the
/// threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero or a loss into a
/// savings claim.
#[cfg(not(inventory_verus))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// Smallest useful downsized allocation in GiB: observed peak storage plus the
/// headroom, floored at the minimum. The observed peak scales the current
/// allocation by the proven utilization percent.
#[cfg(not(inventory_verus))]
fn checked_underused_target_gib(db: DbEvidence) -> Option<i128> {
    let peak = db
        .observed_peak_utilization_percent?
        .checked_mul(db.allocated_gib)?
        / 100;
    let candidate = peak.checked_add(DOWNSIZE_HEADROOM_GIB)?;
    Some(candidate.max(MINIMUM_DOWNSIZE_GIB))
}

/// Every proven quantity must be non-negative and a percent must not exceed
/// 100; absent means unknown, not zero.
#[cfg(not(inventory_verus))]
fn validate_quantities(db: DbEvidence) -> Result<(), NotAssessedReason> {
    if db.allocated_gib < 0
        || db.provisioned_throughput_mbps.is_some_and(|mbps| mbps < 0)
        || db
            .observed_peak_utilization_percent
            .is_some_and(|percent| !(0..=100).contains(&percent))
        || db
            .observed_peak_throughput_mbps
            .is_some_and(|mbps| mbps < 0)
        || db.lookback_hours.is_some_and(|hours| hours < 0)
    {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    Ok(())
}

/// Classify one database against one check. Returns `NotEligible` when the
/// database class or quantity does not match the check's eligibility,
/// `NotAssessed` when required evidence is missing, otherwise the threshold
/// comparison decides `Priced` vs `BelowThreshold`.
/// Immutable source-unit policy metadata. Billing rates are joined separately
/// from the evidence quantities by the caller; these hygiene policies alone
/// do not make a billing claim.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySpec {
    pub id: CheckId,
    pub eligible_kind: DbKind,
    pub aws_quantity: &'static str,
    pub quantity_unit: &'static str,
    pub signal: &'static str,
    pub threshold: i128,
    pub minimum_lookback_hours: i128,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const POLICIES: [PolicySpec; 2] = [
    PolicySpec {
        id: CheckId::ExcessThroughput,
        eligible_kind: DbKind::ProvisionedThroughput,
        aws_quantity: "Provisioned throughput MB/s + observed peak use MB/s",
        quantity_unit: "MB/s",
        signal: "Observed peak at most 8 MB/s with provisioned throughput above 8 MB/s",
        threshold: 8,
        minimum_lookback_hours: REQUIRED_LOOKBACK_HOURS,
        exclusions: "Missing interval, use metric, scope, or provisioned throughput; deletion protection or retention lock",
        remediation: "Review and reduce provisioned throughput to observed demand when cleanup is unprotected",
    },
    PolicySpec {
        id: CheckId::UnderusedStorage,
        eligible_kind: DbKind::GeneralPurpose,
        aws_quantity: "AllocatedStorage + observed storage-utilization peak",
        quantity_unit: "GiB and percent",
        signal: "Peak utilization below 10% over complete lookback",
        threshold: UNDERUSED_STORAGE_PERCENT,
        minimum_lookback_hours: REQUIRED_LOOKBACK_HOURS,
        exclusions: "Below 100 GiB; missing interval, metric, or scope; deletion protection or retention lock",
        remediation: "Review a downsized allocation retaining 20 GiB headroom when cleanup is unprotected",
    },
];

/// Deployed RDS controls that independently suppress cleanup guidance.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CleanupGuards {
    pub deletion_protection: bool,
    pub retention_locked: bool,
}

#[cfg(not(inventory_verus))]
impl CleanupGuards {
    pub const fn blocks_cleanup(self) -> bool {
        self.deletion_protection || self.retention_locked
    }
}

/// One assessed evidence row; private fields cannot be altered after evaluation.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentRow {
    subject: [u8; 32],
    check: CheckId,
    evidence: DbEvidence,
    rates: Rates,
    savings_threshold: i128,
    cleanup_guards: CleanupGuards,
    classification: Classification,
}

#[cfg(not(inventory_verus))]
impl AssessmentRow {
    pub const fn subject(&self) -> &[u8; 32] {
        &self.subject
    }
    pub const fn check(&self) -> CheckId {
        self.check
    }
    pub const fn evidence(&self) -> DbEvidence {
        self.evidence
    }
    pub const fn rates(&self) -> Rates {
        self.rates
    }
    pub const fn savings_threshold(&self) -> i128 {
        self.savings_threshold
    }
    pub const fn cleanup_guards(&self) -> CleanupGuards {
        self.cleanup_guards
    }
    pub const fn classification(&self) -> Classification {
        self.classification
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentInput {
    pub subject: [u8; 32],
    pub check: CheckId,
    pub evidence: DbEvidence,
    pub rates: Rates,
    pub savings_threshold: i128,
    pub cleanup_guards: CleanupGuards,
}

/// Evaluate a fresh request as a complete publication batch. Identical
/// duplicates collapse; contradictory duplicates become explicitly unknown.
/// Results never retain state from a previous call.
#[cfg(not(inventory_verus))]
pub fn assess_batch(inputs: &[AssessmentInput]) -> Vec<AssessmentRow> {
    let mut rows: Vec<AssessmentRow> = Vec::with_capacity(inputs.len());
    for input in inputs {
        if let Some(existing) = rows
            .iter_mut()
            .find(|row| row.subject == input.subject && row.check == input.check)
        {
            if existing.classification
                == Classification::NotAssessed(NotAssessedReason::DuplicateEvidence)
            {
                continue;
            }
            if existing.evidence != input.evidence
                || existing.rates != input.rates
                || existing.savings_threshold != input.savings_threshold
                || existing.cleanup_guards != input.cleanup_guards
            {
                existing.classification =
                    Classification::NotAssessed(NotAssessedReason::DuplicateEvidence);
            }
            continue;
        }
        let classification = if input.cleanup_guards.blocks_cleanup() {
            Classification::NotEligible
        } else {
            classify(
                input.check,
                input.evidence,
                input.rates,
                input.savings_threshold,
            )
        };
        rows.push(AssessmentRow {
            subject: input.subject,
            check: input.check,
            evidence: input.evidence,
            rates: input.rates,
            savings_threshold: input.savings_threshold,
            cleanup_guards: input.cleanup_guards,
            classification,
        });
    }
    rows
}

#[cfg(not(inventory_verus))]
pub fn classify(check: CheckId, db: DbEvidence, rates: Rates, threshold: i128) -> Classification {
    let eligible = match check {
        CheckId::ExcessThroughput => db.db_kind == DbKind::ProvisionedThroughput,
        CheckId::UnderusedStorage => {
            db.db_kind == DbKind::GeneralPurpose && db.allocated_gib >= MINIMUM_DOWNSIZE_GIB
        }
    };
    if !eligible {
        return Classification::NotEligible;
    }
    // Both checks price only quantities proven over a proven observation
    // interval; without the lookback the hygiene signal is not evidenced.
    if !db.dependency_scope_proven {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    if let Err(reason) = validate_quantities(db) {
        return Classification::NotAssessed(reason);
    }
    let Some(hours) = db.lookback_hours else {
        return Classification::NotAssessed(NotAssessedReason::MissingLookback);
    };
    if hours < REQUIRED_LOOKBACK_HOURS {
        return Classification::NotAssessed(NotAssessedReason::InsufficientLookback);
    }
    let invalid_rate = match check {
        CheckId::ExcessThroughput => rates.throughput_per_mbps_month,
        CheckId::UnderusedStorage => rates.storage_per_gib_month,
    }
    .is_some_and(|rate| rate < 0);
    if invalid_rate {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    match check {
        CheckId::ExcessThroughput => {
            let Some(throughput) = db.provisioned_throughput_mbps else {
                return Classification::NotAssessed(
                    NotAssessedReason::MissingProvisionedThroughput,
                );
            };
            let Some(observed) = db.observed_peak_throughput_mbps else {
                return Classification::NotAssessed(
                    NotAssessedReason::MissingThroughputObservation,
                );
            };
            let Some(rate) = rates.throughput_per_mbps_month else {
                return Classification::NotAssessed(NotAssessedReason::MissingThroughputRate);
            };
            if rate < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidRate);
            }
            if throughput <= EXCESS_THROUGHPUT_CEILING_MBPS
                || observed > EXCESS_THROUGHPUT_CEILING_MBPS
                || observed > throughput
            {
                return Classification::NotEligible;
            }
            let Some(excess) = throughput.checked_sub(EXCESS_THROUGHPUT_CEILING_MBPS) else {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            };
            if excess == 0 {
                return Classification::NotEligible;
            }
            match excess.checked_mul(rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(delta) => threshold_classification(delta, threshold),
            }
        }
        CheckId::UnderusedStorage => {
            let Some(peak) = db.observed_peak_utilization_percent else {
                return Classification::NotAssessed(NotAssessedReason::MissingObservation);
            };
            let Some(rate) = rates.storage_per_gib_month else {
                return Classification::NotAssessed(NotAssessedReason::MissingStorageRate);
            };
            if rate < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidRate);
            }
            if peak >= UNDERUSED_STORAGE_PERCENT {
                return Classification::NotEligible;
            }
            let Some(target) = checked_underused_target_gib(db) else {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            };
            let Some(gib_delta) = db.allocated_gib.checked_sub(target) else {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            };
            if gib_delta <= 0 {
                return Classification::NotEligible;
            }
            match gib_delta.checked_mul(rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(delta) => threshold_classification(delta, threshold),
            }
        }
    }
}

#[cfg(not(inventory_verus))]
pub mod consumer;

#[cfg(all(test, not(inventory_verus)))]
mod tests;

#[cfg(all(test, not(inventory_verus)))]
mod consumer_tests {
    use super::consumer::consumer_tests;

    #[test]
    fn priced_projection_and_adverse_recovery() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::priced_projection_and_adverse_recovery()?;
        Ok(())
    }

    #[test]
    fn production_price_resolution_fails_closed_and_recovers()
    -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::production_price_resolution_fails_closed_and_recovers()?;
        Ok(())
    }

    #[test]
    fn future_dated_or_foreign_region_rates_are_not_claimed()
    -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::future_dated_or_foreign_region_rates_are_not_claimed()?;
        Ok(())
    }

    #[test]
    fn stale_finding_and_foreign_identity_are_rejected() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::stale_finding_and_foreign_identity_are_rejected()?;
        Ok(())
    }

    #[test]
    fn redaction_withholds_account_but_retains_amount() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::redaction_withholds_account_but_retains_amount()?;
        Ok(())
    }

    #[test]
    fn duplicate_binding_fails_but_batch_projects_distinct()
    -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::duplicate_binding_fails_but_batch_projects_distinct()?;
        Ok(())
    }
}
