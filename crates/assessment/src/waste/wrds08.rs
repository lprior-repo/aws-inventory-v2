//! wrds08 — expired temporary RDS clone assessment.
//!
//! Pure, deterministic evidence classification. Expiry is accepted only from
//! the explicit `temporary-clone-expires-at` AWS tag, observed across the
//! policy lookback. Dependency scope and billable storage must be independently
//! proven. A hygiene signal alone never creates savings; a price quote must be
//! bound to the same resource, region, storage class, engine, deployment, and
//! dependency scope, and use GB-month units.
#[cfg(inventory_verus)]
use vstd::prelude::*;

mod flux_core;
#[cfg(not(inventory_verus))]
use crate::prices::p01::{Currency, Unit};
#[cfg(not(inventory_verus))]
use crate::prices::p02::PriceInstant;
#[cfg(not(inventory_verus))]
use crate::prices::rate::ResolvedRate;
#[cfg(not(inventory_verus))]
use inventory_core::inventory::Region;
#[cfg(not(inventory_verus))]
use sha2::{Digest, Sha256};

/// Stable policy identity. Never renumbered or reused for another signal.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExpiredTemporaryClone,
}

impl CheckId {
    #[cfg(not(inventory_verus))]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExpiredTemporaryClone => "wrds08.expired_temporary_clone",
        }
    }
}

/// The only resource kind eligible for this policy.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    TemporaryRdsClone,
    OtherRdsResource,
}

/// Temporary-clone marker explicitly observed in `rds:ListTagsForResource`.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloneMarker {
    pub source: CloneMarkerSource,
    pub is_temporary_clone: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloneMarkerSource {
    TemporaryCloneTag,
    Other,
}

/// Lifecycle as reported by `rds:DescribeDBInstances`.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DbState {
    Available,
    Creating,
    Modifying,
    Deleting,
    Stopped,
}

/// RDS storage class reported by `rds:DescribeDBInstances`.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageType {
    Gp2,
    Gp3,
    Io1,
    Io2,
    Magnetic,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatabaseEngine {
    AuroraMySql,
    AuroraPostgres,
    MySql,
    Postgres,
    MariaDb,
    Oracle,
    SqlServer,
}

#[cfg(not(inventory_verus))]
fn storage_type_usage(storage_type: StorageType, deployment: Deployment) -> Option<&'static str> {
    if deployment != Deployment::Instance {
        return None;
    }
    Some(match storage_type {
        StorageType::Gp2 => "RDS:GP2-Storage",
        StorageType::Gp3 => "RDS:GP3-Storage",
        StorageType::Io1 | StorageType::Io2 => "RDS:PIOPS-Storage",
        StorageType::Magnetic => "RDS:Storage",
    })
}
impl DatabaseEngine {
    #[cfg(not(inventory_verus))]
    const fn indexed(self) -> &'static str {
        match self {
            Self::AuroraMySql => "Aurora MySQL",
            Self::AuroraPostgres => "Aurora PostgreSQL",
            Self::MySql => "MySQL",
            Self::Postgres => "PostgreSQL",
            Self::MariaDb => "MariaDB",
            Self::Oracle => "Oracle",
            Self::SqlServer => "SQL Server",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deployment {
    Instance,
    MultiAzInstance,
    Aurora,
    MultiAzCluster,
}

impl Deployment {
    #[cfg(not(inventory_verus))]
    const fn indexed(self) -> &'static str {
        match self {
            Self::Instance => "Single-AZ",
            Self::MultiAzInstance => "Multi-AZ",
            Self::Aurora => "Aurora",
            Self::MultiAzCluster => "Multi-AZ DB Cluster",
        }
    }
}

/// Proven provenance for the explicit expiry signal.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpirySource {
    TemporaryCloneExpiresAtTag,
    Other,
}

/// One AWS observation interval, in Unix seconds, inclusive of its endpoints.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationInterval {
    pub started_at: i64,
    pub ended_at: i64,
    pub complete: bool,
}

/// Exact dependency enumeration bound to the same deployed resource.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DependencyScope {
    pub resource_digest: [u8; 32],
    pub scope_digest: [u8; 32],
    pub observed_through: i64,
    pub complete: bool,
    pub dependent_count: u64,
}

/// Explicit expiry, sourced from the temporary-clone expiry tag.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpiryEvidence {
    pub expires_at: i64,
    pub observed_at: i64,
    pub observed_through: i64,
    pub source: ExpirySource,
}

/// Evidence for one deployed RDS subject. Every `Option::None` is unknown,
/// never false or zero. AWS sources: `rds:DescribeDBInstances`,
/// `rds:ListTagsForResource` (expiry tag), and the complete scoped dependency
/// inventory. Storage quantity is allocated GB; price unit is GB-month.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsEvidence {
    pub kind: ResourceKind,
    pub resource_digest: Option<[u8; 32]>,
    pub region_digest: Option<[u8; 32]>,
    pub state: Option<DbState>,
    pub clone_marker: Option<CloneMarker>,
    pub expiry: Option<ExpiryEvidence>,
    pub observation: Option<ObservationInterval>,
    pub dependency_scope: Option<DependencyScope>,
    pub allocated_storage_gib: Option<i128>,
    pub storage_type: Option<StorageType>,
    pub database_engine: Option<DatabaseEngine>,
    pub deployment: Option<Deployment>,
    pub deletion_protection: Option<bool>,
    pub retention_until: Option<i64>,
}

/// A price resolved from the published index and bound to one evidenced RDS
/// subject. Private fields prevent callers from manufacturing amounts/digests.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceEvidence {
    resource_digest: [u8; 32],
    region_digest: [u8; 32],
    source_digest: [u8; 32],
    source_date: (u16, u8, u8),
    effective_date: (u16, u8, u8),
    effective_at: i64,
    effective_until: Option<i64>,
    identity_verified: bool,
    currency: [u8; 3],
    storage_type: StorageType,
    database_engine: DatabaseEngine,
    deployment: Deployment,
    scope_digest: [u8; 32],
    unit: PriceUnit,
    usd_micros_per_unit: Option<i128>,
}

impl PriceEvidence {
    /// Trusted producer boundary: resolve and validate a quote against the loaded,
    /// dated AWS price index before constructing this evidence.
    #[cfg(not(inventory_verus))]
    pub fn from_resolved_rate(
        evidence: RdsEvidence,
        region: &Region,
        resolved: ResolvedRate<'_>,
    ) -> Option<Self> {
        let resource_digest = evidence.resource_digest?;
        let region_digest = evidence.region_digest?;
        let expected_region: [u8; 32] = Sha256::digest(region.as_str().as_bytes()).into();
        if region_digest != expected_region {
            return None;
        }
        let storage_type = evidence.storage_type?;
        let database_engine = evidence.database_engine?;
        let deployment = evidence.deployment?;
        let usage_type = storage_type_usage(storage_type, deployment)?;
        let scope = evidence.dependency_scope?;
        let interval = evidence.observation?;
        if !interval.complete
            || interval.started_at > interval.ended_at
            || scope.observed_through < interval.ended_at
            || scope.scope_digest == [0; 32]
        {
            return None;
        }
        if !scope.complete || scope.resource_digest != resource_digest || scope.dependent_count != 0
        {
            return None;
        }
        let scope_digest = scope.scope_digest;
        let index = resolved.source();
        let offer = resolved.offer();
        let publication_at = PriceInstant::parse(index.publication_timestamp()).ok()?;
        if price_instant_unix_timestamp(publication_at)? > interval.ended_at {
            return None;
        }
        let resolved_rate = resolved.rate();
        let rate = resolved_rate.as_rate()?;
        let effective_interval = resolved_rate.effective_interval();
        let effective_at = price_instant_unix_timestamp(effective_interval.starts_at())?;
        let effective_until = effective_interval
            .ends_at()
            .map(price_instant_unix_timestamp)
            .transpose()?;
        if !effective_window_contains_observation(effective_at, effective_until, interval.ended_at)
        {
            return None;
        }
        let dimensions = offer.dimensions();
        let dimension = |name: &str| {
            dimensions
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| *value)
        };
        if !resolved_identity_matches(
            index.region() == region,
            index.partition().accepts_region(region.as_str()),
            offer.product_family() == Some("Database Storage"),
            dimensions.len() == 4
                && dimension("regionCode")? == region.as_str()
                && dimension("usagetype")? == usage_type
                && dimension("databaseEngine")? == database_engine.indexed()
                && dimension("deploymentOption")? == deployment.indexed(),
            resolved_rate.rate().term_type() == "OnDemand"
                && resolved_rate.effective_interval().starts_at().date() == rate.rate_date()
                && effective_date_not_after_source(
                    (
                        rate.rate_date().year(),
                        rate.rate_date().month(),
                        rate.rate_date().day(),
                    ),
                    (
                        index.source_date().year(),
                        index.source_date().month(),
                        index.source_date().day(),
                    ),
                ),
            rate.unit() == Unit::GBMonth,
            rate.amount().currency() == Currency::USD,
        ) {
            return None;
        }
        if !date_is_at_or_before_interval(index.source_date(), interval.ended_at)
            || !date_is_at_or_before_interval(rate.rate_date(), interval.ended_at)
        {
            return None;
        }
        let scaled_usd = rate.amount().scaled_units();
        if !flux_core::scaled_usd_is_exact(scaled_usd) {
            return None;
        }
        let usd_micros_per_unit = scaled_usd / 10_000;
        Some(Self {
            resource_digest,
            region_digest,
            source_digest: *index.source_sha256(),
            source_date: (
                index.source_date().year(),
                index.source_date().month(),
                index.source_date().day(),
            ),
            effective_date: (
                rate.rate_date().year(),
                rate.rate_date().month(),
                rate.rate_date().day(),
            ),
            effective_at,
            effective_until,
            identity_verified: true,
            currency: *b"USD",
            storage_type,
            database_engine,
            deployment,
            scope_digest,
            unit: PriceUnit::GbMonth,
            usd_micros_per_unit: Some(usd_micros_per_unit),
        })
    }
}

#[cfg(not(inventory_verus))]
fn price_instant_unix_timestamp(instant: PriceInstant) -> Option<i64> {
    let date = instant.date();
    let month = time::Month::try_from(date.month()).ok()?;
    let date = time::Date::from_calendar_date(i32::from(date.year()), month, date.day()).ok()?;
    date.midnight()
        .unix_timestamp()
        .checked_add(i64::from(instant.second_of_day()))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (start <= observation && effective_interval_covers_observation(end, observation)),
))]
fn effective_window_contains_observation(start: i64, end: Option<i64>, observation: i64) -> bool {
    start <= observation && effective_interval_covers_observation(end, observation)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (effective.0 < source.0 || (effective.0 == source.0 && effective.1 < source.1)
        || (effective.0 == source.0 && effective.1 == source.1 && effective.2 <= source.2)),
))]
pub(crate) fn effective_date_not_after_source(
    effective: (u16, u8, u8),
    source: (u16, u8, u8),
) -> bool {
    effective <= source
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (region_matches && partition_matches && product_matches && dimensions_match
        && term_matches && unit_matches && currency_matches),
))]
pub(crate) fn resolved_identity_matches(
    region_matches: bool,
    partition_matches: bool,
    product_matches: bool,
    dimensions_match: bool,
    term_matches: bool,
    unit_matches: bool,
    currency_matches: bool,
) -> bool {
    region_matches
        && partition_matches
        && product_matches
        && dimensions_match
        && term_matches
        && unit_matches
        && currency_matches
}

#[cfg(not(inventory_verus))]
fn date_is_at_or_before_interval(date: crate::prices::p01::PriceDate, timestamp: i64) -> bool {
    let Ok(observed) = time::OffsetDateTime::from_unix_timestamp(timestamp) else {
        return false;
    };
    let Ok(month) = time::Month::try_from(date.month()) else {
        return false;
    };
    let Ok(effective) = time::Date::from_calendar_date(i32::from(date.year()), month, date.day())
    else {
        return false;
    };
    effective <= observed.date()
}

impl PriceEvidence {
    #[cfg(not(inventory_verus))]
    pub const fn source_digest(self) -> [u8; 32] {
        self.source_digest
    }
    #[cfg(not(inventory_verus))]
    pub const fn resource_digest(self) -> [u8; 32] {
        self.resource_digest
    }
    #[cfg(not(inventory_verus))]
    pub const fn region_digest(self) -> [u8; 32] {
        self.region_digest
    }
    #[cfg(not(inventory_verus))]
    pub const fn scope_digest(self) -> [u8; 32] {
        self.scope_digest
    }
    #[cfg(not(inventory_verus))]
    pub const fn source_date(self) -> (u16, u8, u8) {
        self.source_date
    }
    #[cfg(not(inventory_verus))]
    pub const fn effective_date(self) -> (u16, u8, u8) {
        self.effective_date
    }
    #[cfg(not(inventory_verus))]
    pub const fn effective_at(self) -> i64 {
        self.effective_at
    }
    #[cfg(not(inventory_verus))]
    pub const fn effective_until(self) -> Option<i64> {
        self.effective_until
    }
    #[cfg(not(inventory_verus))]
    pub const fn currency(self) -> [u8; 3] {
        self.currency
    }
    #[cfg(not(inventory_verus))]
    pub const fn storage_type(self) -> StorageType {
        self.storage_type
    }
    #[cfg(not(inventory_verus))]
    pub const fn database_engine(self) -> DatabaseEngine {
        self.database_engine
    }
    #[cfg(not(inventory_verus))]
    pub const fn deployment(self) -> Deployment {
        self.deployment
    }
    #[cfg(not(inventory_verus))]
    pub const fn unit(self) -> PriceUnit {
        self.unit
    }
    #[cfg(not(inventory_verus))]
    pub const fn usd_micros_per_unit(self) -> Option<i128> {
        self.usd_micros_per_unit
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == (evidence.resource_digest == Some(self.resource_digest)),
    ))]
    pub fn resource_bound_to(self, evidence: RdsEvidence) -> bool {
        evidence.resource_digest == Some(self.resource_digest)
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == (evidence.region_digest == Some(self.region_digest)),
    ))]
    pub fn region_bound_to(self, evidence: RdsEvidence) -> bool {
        evidence.region_digest == Some(self.region_digest)
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == (match evidence.dependency_scope {
            Some(scope) => scope.scope_digest == self.scope_digest
                && scope.resource_digest == self.resource_digest,
            None => false,
        }),
    ))]
    pub fn exact_scope_bound_to(self, evidence: RdsEvidence) -> bool {
        match evidence.dependency_scope {
            Some(scope) => {
                scope.scope_digest == self.scope_digest
                    && scope.resource_digest == self.resource_digest
            }
            None => false,
        }
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == (self.effective_at <= observed_at && match self.effective_until {
            Some(end) => observed_at < end,
            None => true,
        }),
    ))]
    pub fn effective_at_observation(self, observed_at: i64) -> bool {
        self.effective_at <= observed_at
            && match self.effective_until {
                Some(end) => observed_at < end,
                None => true,
            }
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == (self.identity_verified && self.currency == *b"USD"
            && self.unit == PriceUnit::GbMonth && self.source_digest != [0; 32]
            && self.source_date != (0, 0, 0) && self.effective_date != (0, 0, 0)
            && effective_date_not_after_source(self.effective_date, self.source_date)),
    ))]
    pub fn quote_metadata_valid(self) -> bool {
        self.identity_verified
            && self.currency == *b"USD"
            && self.unit == PriceUnit::GbMonth
            && self.source_digest != [0; 32]
            && self.source_date != (0, 0, 0)
            && self.effective_date != (0, 0, 0)
            && effective_date_not_after_source(self.effective_date, self.source_date)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceUnit {
    GbMonth,
    Other,
}

pub const EXPIRY_THRESHOLD_SECONDS: i64 = 30 * 24 * 60 * 60;
pub const LOOKBACK_SECONDS: i64 = 30 * 24 * 60 * 60;
pub const MONTHLY_THRESHOLD_MICROS: i128 = 10_000_000;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (end.is_none() || observation < end.unwrap()),
))]
pub(crate) fn effective_interval_covers_observation(end: Option<i64>, observation: i64) -> bool {
    match end {
        Some(end) => observation < end,
        None => true,
    }
}

/// Policy facts are static and table-driven; expiry grace/lookback is 30 days
/// and the minimum priced monthly component is USD 10.00.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySpec {
    pub id: CheckId,
    pub eligible_kind: ResourceKind,
    pub aws_source: &'static str,
    pub quantity_unit: &'static str,
    pub evidenced_signal: &'static str,
    pub expiry_threshold_seconds: i64,
    pub lookback_seconds: i64,
    pub exclusions: &'static str,
    pub remediation: &'static str,
    pub monthly_threshold_micros: i128,
}

#[cfg(not(inventory_verus))]
pub const POLICIES: &[PolicySpec] = &[POLICY];

#[cfg(not(inventory_verus))]
pub const EXPIRY_TAG_NAME: &str = "temporary-clone-expires-at";
#[cfg(not(inventory_verus))]
pub const CLONE_MARKER_TAG_NAME: &str = "temporary-clone";

#[cfg(not(inventory_verus))]
pub const POLICY: PolicySpec = PolicySpec {
    id: CheckId::ExpiredTemporaryClone,
    eligible_kind: ResourceKind::TemporaryRdsClone,
    aws_source: "rds:DescribeDBInstances + rds:ListTagsForResource + complete dependency scope",
    quantity_unit: "GB-month",
    evidenced_signal: "temporary-clone-expires-at tag is at least 30 days old",
    expiry_threshold_seconds: EXPIRY_THRESHOLD_SECONDS,
    lookback_seconds: LOOKBACK_SECONDS,
    exclusions: "active/not-yet-expired clone, dependent resources, protected DB, active retention",
    remediation:
        "review the clone and dependencies, then remove only if unprotected and retention has ended",
    monthly_threshold_micros: MONTHLY_THRESHOLD_MICROS,
};

/// Why a required observation cannot support either a match or a negative.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingResourceIdentity,
    MissingRegion,
    MissingLifecycle,
    MissingCloneMarker,
    MissingExpiry,
    MissingObservationInterval,
    InvalidObservationInterval,
    InsufficientLookback,
    MissingDependencyScope,
    InvalidDependencyScope,
    MissingStorageQuantity,
    MissingStorageType,
    InvalidStorageQuantity,
    MissingProtectionObservation,
    MissingRetentionObservation,
    MissingPrice,
    InvalidPrice,
    PriceBindingMismatch,
    ArithmeticOverflow,
    ConflictingDuplicateEvidence,
}

/// Protection/retention can suppress cleanup guidance without erasing the
/// separately proven cost component.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guidance {
    ReviewAndCleanupEligible,
    BlockedByProtection,
    BlockedByRetention,
}

/// One policy/resource result. Only `Priced` has a savings component.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced {
        monthly_savings_micros: i128,
        guidance: Guidance,
    },
    BelowThreshold {
        monthly_cost_micros: i128,
    },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

/// Pure single-subject boundary. Missing evidence is unknown, and an active
/// counterexample or dependency is explicitly ineligible. No result is cached.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    if evidence.kind != ResourceKind::TemporaryRdsClone {
        result == Classification::NotEligible
    } else {
        match evidence.resource_digest {
            None => result == Classification::NotAssessed(NotAssessedReason::MissingResourceIdentity),
            Some(resource) => match evidence.region_digest {
                None => result == Classification::NotAssessed(NotAssessedReason::MissingRegion),
                Some(region) => match evidence.state {
                    None => result == Classification::NotAssessed(NotAssessedReason::MissingLifecycle),
                    Some(state) => if state != DbState::Available {
                        result == Classification::NotEligible
                    } else {
                        match evidence.clone_marker {
                            None => result == Classification::NotAssessed(NotAssessedReason::MissingCloneMarker),
                            Some(marker) => if marker.source != CloneMarkerSource::TemporaryCloneTag {
                                result == Classification::NotAssessed(NotAssessedReason::MissingCloneMarker)
                            } else if !marker.is_temporary_clone {
                                result == Classification::NotEligible
                            } else {
                                match evidence.expiry {
                                    None => result == Classification::NotAssessed(NotAssessedReason::MissingExpiry),
                                    Some(expiry) => if expiry.source != ExpirySource::TemporaryCloneExpiresAtTag {
                                        result == Classification::NotAssessed(NotAssessedReason::MissingExpiry)
                                    } else {
                                        match evidence.observation {
                                            None => result == Classification::NotAssessed(NotAssessedReason::MissingObservationInterval),
                                            Some(interval) => if interval.started_at > interval.ended_at || !interval.complete {
                                                result == Classification::NotAssessed(NotAssessedReason::InvalidObservationInterval)
                                            } else {
                                                match interval.ended_at as int - interval.started_at as int {
                                                    span if span < i64::MIN as int || span > i64::MAX as int =>
                                                        result == Classification::NotAssessed(NotAssessedReason::InvalidObservationInterval),
                                                    span => if span < LOOKBACK_SECONDS as int
                                                        || expiry.observed_at > interval.started_at
                                                        || expiry.observed_through < interval.ended_at {
                                                        result == Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
                                                    } else if expiry.expires_at > interval.ended_at {
                                                        result == Classification::NotEligible
                                                    } else {
                                                        match interval.ended_at as int - expiry.expires_at as int {
                                                            age if age < i64::MIN as int || age > i64::MAX as int =>
                                                                result == Classification::NotAssessed(NotAssessedReason::InvalidObservationInterval),
                                                            age => if age < EXPIRY_THRESHOLD_SECONDS as int {
                                                                result == Classification::NotEligible
                                                            } else {
                                                                match evidence.dependency_scope {
                                                                    None => result == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
                                                                    Some(scope) => if !scope.complete
                                                                        || scope.resource_digest != resource
                                                                        || scope.observed_through < interval.ended_at
                                                                        || scope.scope_digest == [0; 32] {
                                                                        result == Classification::NotAssessed(NotAssessedReason::InvalidDependencyScope)
                                                                    } else if scope.dependent_count != 0 {
                                                                        result == Classification::NotEligible
                                                                    } else {
                                                                        match evidence.allocated_storage_gib {
                                                                            None => result == Classification::NotAssessed(NotAssessedReason::MissingStorageQuantity),
                                                                            Some(quantity) => match evidence.storage_type {
                                                                                None => result == Classification::NotAssessed(NotAssessedReason::MissingStorageType),
                                                                                Some(storage_type) => if quantity <= 0 {
                                                                                    result == Classification::NotAssessed(NotAssessedReason::InvalidStorageQuantity)
                                                                                } else {
                                                                                    match evidence.deletion_protection {
                                                                                        None => result == Classification::NotAssessed(NotAssessedReason::MissingProtectionObservation),
                                                                                        Some(protected) => match evidence.retention_until {
                                                                                            None => result == Classification::NotAssessed(NotAssessedReason::MissingRetentionObservation),
                                                                                            Some(retention_until) => match price {
                                                                                                None => result == Classification::NotAssessed(NotAssessedReason::MissingPrice),
                                                                                                Some(price) => if !price.identity_verified
                                                                                                    || price.resource_digest != resource
                                                                                                    || price.region_digest != region
                                                                                                    || price.unit != PriceUnit::GbMonth
                                                                                                    || price.storage_type != storage_type
                                                                                                    || price.currency != *b"USD"
                                                                                                    || price.source_digest == [0; 32]
                                                                                                    || price.source_date == (0, 0, 0)
                                                                                                    || price.effective_date == (0, 0, 0)
                                                                                                    || !(price.effective_date.0 < price.source_date.0
                                                                                                        || (price.effective_date.0 == price.source_date.0 && price.effective_date.1 < price.source_date.1)
                                                                                                        || (price.effective_date.0 == price.source_date.0 && price.effective_date.1 == price.source_date.1 && price.effective_date.2 <= price.source_date.2))
                                                                                                    || !(price.effective_at <= interval.ended_at
                                                                                                        && match price.effective_until {
                                                                                                            Some(end) => interval.ended_at < end,
                                                                                                            None => true,
                                                                                                        })
                                                                                                    || price.scope_digest != scope.scope_digest
                                                                                                    || evidence.database_engine != Some(price.database_engine)
                                                                                                    || evidence.deployment != Some(price.deployment) {
                                                                                                    result == Classification::NotAssessed(NotAssessedReason::PriceBindingMismatch)
                                                                                                } else {
                                                                                                    match price.usd_micros_per_unit {
                                                                                                        None => result == Classification::NotAssessed(NotAssessedReason::MissingPrice),
                                                                                                        Some(rate) => if rate <= 0 {
                                                                                                            result == Classification::NotAssessed(NotAssessedReason::InvalidPrice)
                                                                                                        } else {
                                                                                                            match quantity as int * rate as int {
                                                                                                                product if product < i128::MIN as int || product > i128::MAX as int =>
                                                                                                                    result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                                                                                                                product if product < MONTHLY_THRESHOLD_MICROS as int =>
                                                                                                                    result matches Classification::BelowThreshold { monthly_cost_micros }
                                                                                                                        && monthly_cost_micros as int == product,
                                                                                                                product => if protected {
                                                                                                                    result matches Classification::Priced { monthly_savings_micros, guidance }
                                                                                                                        && monthly_savings_micros as int == product
                                                                                                                        && guidance == Guidance::BlockedByProtection
                                                                                                                } else if retention_until > interval.ended_at {
                                                                                                                    result matches Classification::Priced { monthly_savings_micros, guidance }
                                                                                                                        && monthly_savings_micros as int == product
                                                                                                                        && guidance == Guidance::BlockedByRetention
                                                                                                                } else {
                                                                                                                    result matches Classification::Priced { monthly_savings_micros, guidance }
                                                                                                                        && monthly_savings_micros as int == product
                                                                                                                        && guidance == Guidance::ReviewAndCleanupEligible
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
    },
))]
pub fn classify(evidence: RdsEvidence, price: Option<PriceEvidence>) -> Classification {
    if evidence.kind != ResourceKind::TemporaryRdsClone {
        return Classification::NotEligible;
    }
    let Some(resource) = evidence.resource_digest else {
        return Classification::NotAssessed(NotAssessedReason::MissingResourceIdentity);
    };
    let Some(region) = evidence.region_digest else {
        return Classification::NotAssessed(NotAssessedReason::MissingRegion);
    };
    let Some(state) = evidence.state else {
        return Classification::NotAssessed(NotAssessedReason::MissingLifecycle);
    };
    if state != DbState::Available {
        return Classification::NotEligible;
    }
    let Some(marker) = evidence.clone_marker else {
        return Classification::NotAssessed(NotAssessedReason::MissingCloneMarker);
    };
    if marker.source != CloneMarkerSource::TemporaryCloneTag {
        return Classification::NotAssessed(NotAssessedReason::MissingCloneMarker);
    }
    if !marker.is_temporary_clone {
        return Classification::NotEligible;
    }
    let Some(expiry) = evidence.expiry else {
        return Classification::NotAssessed(NotAssessedReason::MissingExpiry);
    };
    if expiry.source != ExpirySource::TemporaryCloneExpiresAtTag {
        return Classification::NotAssessed(NotAssessedReason::MissingExpiry);
    }
    let Some(interval) = evidence.observation else {
        return Classification::NotAssessed(NotAssessedReason::MissingObservationInterval);
    };
    if !flux_core::observation_interval_valid(
        interval.started_at,
        interval.ended_at,
        interval.complete,
    ) {
        return Classification::NotAssessed(NotAssessedReason::InvalidObservationInterval);
    }
    let Some(observed_span) = interval.ended_at.checked_sub(interval.started_at) else {
        return Classification::NotAssessed(NotAssessedReason::InvalidObservationInterval);
    };
    if !flux_core::threshold_met(i128::from(observed_span), i128::from(LOOKBACK_SECONDS))
        || expiry.observed_at > interval.started_at
        || expiry.observed_through < interval.ended_at
    {
        return Classification::NotAssessed(NotAssessedReason::InsufficientLookback);
    }
    if expiry.expires_at > interval.ended_at {
        return Classification::NotEligible;
    }
    let Some(expired_age) = interval.ended_at.checked_sub(expiry.expires_at) else {
        return Classification::NotAssessed(NotAssessedReason::InvalidObservationInterval);
    };
    if !flux_core::threshold_met(
        i128::from(expired_age),
        i128::from(EXPIRY_THRESHOLD_SECONDS),
    ) {
        return Classification::NotEligible;
    }
    let Some(scope) = evidence.dependency_scope else {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    };
    if !scope.complete
        || scope.resource_digest != resource
        || scope.observed_through < interval.ended_at
        || scope.scope_digest == [0; 32]
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidDependencyScope);
    }
    if scope.dependent_count != 0 {
        return Classification::NotEligible;
    }
    let Some(quantity) = evidence.allocated_storage_gib else {
        return Classification::NotAssessed(NotAssessedReason::MissingStorageQuantity);
    };
    let Some(storage_type) = evidence.storage_type else {
        return Classification::NotAssessed(NotAssessedReason::MissingStorageType);
    };
    if quantity <= 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidStorageQuantity);
    }
    let Some(protected) = evidence.deletion_protection else {
        return Classification::NotAssessed(NotAssessedReason::MissingProtectionObservation);
    };
    let Some(retention_until) = evidence.retention_until else {
        return Classification::NotAssessed(NotAssessedReason::MissingRetentionObservation);
    };
    let Some(price) = price else {
        return Classification::NotAssessed(NotAssessedReason::MissingPrice);
    };
    if !price.identity_verified
        || price.resource_digest != resource
        || price.region_digest != region
        || price.unit != PriceUnit::GbMonth
        || price.storage_type != storage_type
        || price.currency != *b"USD"
        || price.source_digest == [0; 32]
        || price.source_date == (0, 0, 0)
        || price.effective_date == (0, 0, 0)
        || !effective_date_not_after_source(price.effective_date, price.source_date)
        || !price.effective_at_observation(interval.ended_at)
        || price.scope_digest != scope.scope_digest
        || evidence.database_engine != Some(price.database_engine)
        || evidence.deployment != Some(price.deployment)
    {
        return Classification::NotAssessed(NotAssessedReason::PriceBindingMismatch);
    }
    let Some(rate) = price.usd_micros_per_unit else {
        return Classification::NotAssessed(NotAssessedReason::MissingPrice);
    };
    if rate <= 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidPrice);
    }
    let Some(monthly_cost) = flux_core::checked_product(quantity, rate) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    if !flux_core::threshold_met(monthly_cost, MONTHLY_THRESHOLD_MICROS) {
        return Classification::BelowThreshold {
            monthly_cost_micros: monthly_cost,
        };
    }
    let guidance = if protected {
        Guidance::BlockedByProtection
    } else if retention_until > interval.ended_at {
        Guidance::BlockedByRetention
    } else {
        Guidance::ReviewAndCleanupEligible
    };
    Classification::Priced {
        monthly_savings_micros: monthly_cost,
        guidance,
    }
}

/// One result per (stable policy ID, deployed subject). Conflicting repeated
/// evidence collapses to unknown; input order cannot preserve a prior success.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentItem {
    pub check: CheckId,
    pub subject_digest: Option<[u8; 32]>,
    /// Exact accepted input evidence. Conflicting duplicates deliberately erase it.
    pub evidence: Option<RdsEvidence>,
    pub price: Option<PriceEvidence>,
    pub classification: Classification,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentInput {
    pub evidence: RdsEvidence,
    pub price: Option<PriceEvidence>,
}

#[cfg(not(inventory_verus))]
pub fn assess_batch(inputs: &[AssessmentInput]) -> Vec<AssessmentItem> {
    let mut items: Vec<AssessmentItem> = Vec::new();
    for input in inputs {
        let subject = input.evidence.resource_digest;
        let classification = classify(input.evidence, input.price);
        if let Some(subject) = subject {
            if let Some(existing) = items
                .iter_mut()
                .find(|item| item.check == POLICY.id && item.subject_digest == Some(subject))
            {
                if existing.evidence != Some(input.evidence) || existing.price != input.price {
                    existing.evidence = None;
                    existing.price = None;
                    existing.classification = Classification::NotAssessed(
                        NotAssessedReason::ConflictingDuplicateEvidence,
                    );
                }
                continue;
            }
        }
        items.push(AssessmentItem {
            check: POLICY.id,
            subject_digest: subject,
            evidence: Some(input.evidence),
            price: input.price,
            classification,
        });
    }
    items
}

/// Published consumer view. Its state is private so callers cannot mint a
/// priced publication; every assessment is recomputed from the supplied input.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsumerAssessment {
    items: Vec<AssessmentItem>,
    publication: Vec<AssessmentItem>,
}

#[cfg(not(inventory_verus))]
impl ConsumerAssessment {
    /// All subject/policy results, including explicit unpriced reasons.
    pub fn items(&self) -> &[AssessmentItem] {
        &self.items
    }

    /// Only authentic priced components; unknown and ineligible subjects are absent.
    pub fn publication(&self) -> &[AssessmentItem] {
        &self.publication
    }
}

/// Pure consuming boundary. A rejected call publishes nothing for that subject,
/// and a later valid call is evaluated afresh rather than reusing prior state.
#[cfg(not(inventory_verus))]
pub fn project_consumer(inputs: &[AssessmentInput]) -> ConsumerAssessment {
    let items = assess_batch(inputs);
    let mut publication = Vec::new();
    for item in &items {
        if matches!(item.classification, Classification::Priced { .. }) {
            publication.push(*item);
        }
    }
    ConsumerAssessment { items, publication }
}

/// Resolve one observed RDS subject against a loaded regional AWS price index,
/// then return its consumer projection. An absent or rejected quote remains unpriced.
#[cfg(not(inventory_verus))]
pub fn assess_resolved_observation(
    evidence: RdsEvidence,
    region: &Region,
    resolved: Option<ResolvedRate<'_>>,
) -> ConsumerAssessment {
    let price = resolved.and_then(|rate| PriceEvidence::from_resolved_rate(evidence, region, rate));
    project_consumer(&[AssessmentInput { evidence, price }])
}

#[cfg(test)]
mod tests;
