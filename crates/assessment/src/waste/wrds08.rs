#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wrds08/flux_core.rs"]
mod flux_core;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn array_eq_spec<const N: usize>(left: [u8; N], right: [u8; N]) -> bool {
        left@ =~= right@
    }

    pub closed spec fn price_unit_is_gb_month_spec(unit: PriceUnit) -> bool {
        match unit {
            PriceUnit::GbMonth => true,
            PriceUnit::Other => false,
        }
    }

    pub open spec fn digest_is_zero_spec(digest: [u8; 32]) -> bool {
        digest[0] == 0u8 && digest[1] == 0u8 && digest[2] == 0u8 && digest[3] == 0u8
            && digest[4] == 0u8 && digest[5] == 0u8 && digest[6] == 0u8 && digest[7] == 0u8
            && digest[8] == 0u8 && digest[9] == 0u8 && digest[10] == 0u8 && digest[11] == 0u8
            && digest[12] == 0u8 && digest[13] == 0u8 && digest[14] == 0u8 && digest[15] == 0u8
            && digest[16] == 0u8 && digest[17] == 0u8 && digest[18] == 0u8 && digest[19] == 0u8
            && digest[20] == 0u8 && digest[21] == 0u8 && digest[22] == 0u8 && digest[23] == 0u8
            && digest[24] == 0u8 && digest[25] == 0u8 && digest[26] == 0u8 && digest[27] == 0u8
            && digest[28] == 0u8 && digest[29] == 0u8 && digest[30] == 0u8 && digest[31] == 0u8
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == digest_is_zero_spec(digest),
))]
fn digest_is_zero(digest: [u8; 32]) -> bool {
    digest[0] == 0u8
        && digest[1] == 0u8
        && digest[2] == 0u8
        && digest[3] == 0u8
        && digest[4] == 0u8
        && digest[5] == 0u8
        && digest[6] == 0u8
        && digest[7] == 0u8
        && digest[8] == 0u8
        && digest[9] == 0u8
        && digest[10] == 0u8
        && digest[11] == 0u8
        && digest[12] == 0u8
        && digest[13] == 0u8
        && digest[14] == 0u8
        && digest[15] == 0u8
        && digest[16] == 0u8
        && digest[17] == 0u8
        && digest[18] == 0u8
        && digest[19] == 0u8
        && digest[20] == 0u8
        && digest[21] == 0u8
        && digest[22] == 0u8
        && digest[23] == 0u8
        && digest[24] == 0u8
        && digest[25] == 0u8
        && digest[26] == 0u8
        && digest[27] == 0u8
        && digest[28] == 0u8
        && digest[29] == 0u8
        && digest[30] == 0u8
        && digest[31] == 0u8
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == price_unit_is_gb_month_spec(unit),
))]
fn price_unit_is_gb_month(unit: PriceUnit) -> bool {
    match unit {
        PriceUnit::GbMonth => true,
        PriceUnit::Other => false,
    }
}

#[cfg_attr(inventory_verus, verifier::loop_isolation(false))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == array_eq_spec(left, right),
))]
fn array_equals<const N: usize>(left: [u8; N], right: [u8; N]) -> bool {
    #[cfg(not(inventory_verus))]
    {
        left == right
    }
    #[cfg(inventory_verus)]
    {
        let mut index = 0usize;
        verus_exec_expr! {
            while index < N
                invariant
                    index <= N,
                    forall|i: int| 0 <= i < index ==> left[i] == right[i],
                decreases N - index,
            {
                let Some(left_byte) = left.get(index) else { return false; };
                let Some(right_byte) = right.get(index) else { return false; };
                proof! {
                    assert(left[index as int] == *left_byte);
                    assert(right[index as int] == *right_byte);
                }
                if left_byte != right_byte {
                    proof! {
                        assert(left[index as int] != right[index as int]);
                        assert(!(left@ =~= right@));
                    }
                    return false;
                }
                index = index.saturating_add(1);
            }
        }
        proof! {
            assert forall|i: int| 0 <= i < N implies left[i] == right[i] by {
            }
            assert(left@ =~= right@);
        }
        true
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == storage_type_eq_spec(left, right),
))]
fn storage_type_eq(left: StorageType, right: StorageType) -> bool {
    let result = matches!(
        (left, right),
        (StorageType::Gp2, StorageType::Gp2)
            | (StorageType::Gp3, StorageType::Gp3)
            | (StorageType::Io1, StorageType::Io1)
            | (StorageType::Io2, StorageType::Io2)
            | (StorageType::Magnetic, StorageType::Magnetic)
            | (StorageType::Aurora, StorageType::Aurora)
            | (
                StorageType::AuroraIoOptimized,
                StorageType::AuroraIoOptimized
            )
    );
    #[cfg(inventory_verus)]
    proof! {
        reveal(storage_type_eq_spec);
        assert(result == storage_type_eq_spec(left, right));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == database_engine_eq_spec(left, right),
))]
fn database_engine_eq(left: DatabaseEngine, right: DatabaseEngine) -> bool {
    let result = matches!(
        (left, right),
        (DatabaseEngine::AuroraMySql, DatabaseEngine::AuroraMySql)
            | (
                DatabaseEngine::AuroraPostgres,
                DatabaseEngine::AuroraPostgres
            )
            | (DatabaseEngine::MySql, DatabaseEngine::MySql)
            | (DatabaseEngine::Postgres, DatabaseEngine::Postgres)
            | (DatabaseEngine::MariaDb, DatabaseEngine::MariaDb)
            | (DatabaseEngine::Oracle, DatabaseEngine::Oracle)
            | (DatabaseEngine::SqlServer, DatabaseEngine::SqlServer)
    );
    #[cfg(inventory_verus)]
    proof! {
        reveal(database_engine_eq_spec);
        assert(result == database_engine_eq_spec(left, right));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == deployment_eq_spec(left, right),
))]
fn deployment_eq(left: Deployment, right: Deployment) -> bool {
    let result = matches!(
        (left, right),
        (Deployment::Instance, Deployment::Instance)
            | (Deployment::MultiAzInstance, Deployment::MultiAzInstance)
            | (Deployment::Aurora, Deployment::Aurora)
            | (Deployment::MultiAzCluster, Deployment::MultiAzCluster)
    );
    #[cfg(inventory_verus)]
    proof! {
        reveal(deployment_eq_spec);
        assert(result == deployment_eq_spec(left, right));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == database_engine_matches_spec(observed, expected),
))]
fn database_engine_matches(observed: Option<DatabaseEngine>, expected: DatabaseEngine) -> bool {
    let result = match observed {
        Some(observed_engine) => database_engine_eq(observed_engine, expected),
        None => false,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(database_engine_matches_spec);
        match observed {
            Some(observed_engine) => {
                reveal(database_engine_eq_spec);
                assert(database_engine_eq_spec(observed_engine, expected)
                    == database_engine_matches_spec(Some(observed_engine), expected));
            },
            None => {
                assert(false == database_engine_matches_spec(
                    Option::None, expected,
                ));
            },
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == deployment_matches_spec(observed, expected),
))]
fn deployment_matches(observed: Option<Deployment>, expected: Deployment) -> bool {
    let result = match observed {
        Some(observed_deployment) => deployment_eq(observed_deployment, expected),
        None => false,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(deployment_matches_spec);
        match observed {
            Some(observed_deployment) => {
                reveal(deployment_eq_spec);
                assert(deployment_eq_spec(observed_deployment, expected)
                    == deployment_matches_spec(Some(observed_deployment), expected));
            },
            None => {
                assert(false == deployment_matches_spec(Option::None, expected));
            },
        }
    }
    result
}
#[cfg(not(inventory_verus))]
use crate::prices::p01::{Currency, Rate, Unit};
#[cfg(not(inventory_verus))]
use crate::prices::p02::{IndexedRate, PriceInstant};
#[cfg(not(inventory_verus))]
use crate::prices::rate::ResolvedRate;
#[cfg(not(inventory_verus))]
use inventory_core::inventory::Region;
#[cfg(not(inventory_verus))]
use sha2::{Digest, Sha256};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExpiredTemporaryClone,
}

impl CheckId {
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExpiredTemporaryClone => "rds.expired_temporary_clone",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    TemporaryRdsClone,
    OtherRdsResource,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloneMarker {
    pub source: CloneMarkerSource,
    pub is_temporary_clone: bool,
    pub owner_confirmed_disposable: Option<bool>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloneMarkerSource {
    TemporaryCloneTag,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DbState {
    Available,
    Creating,
    Modifying,
    Deleting,
    Stopped,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageType {
    Gp2,
    Gp3,
    Io1,
    Io2,
    Magnetic,
    Aurora,
    AuroraIoOptimized,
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
#[derive(Clone, Copy)]
struct StorageOffer {
    usage_type: &'static str,
    database_engine: &'static str,
    deployment_option: &'static str,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy)]
enum StorageUsageFamily {
    SingleAz,
    SqlServerMirror,
    MultiAz,
    MultiAzCluster,
    Aurora,
}

#[cfg(not(inventory_verus))]
fn storage_usage_type(
    storage_type: StorageType,
    family: StorageUsageFamily,
) -> Option<&'static str> {
    use StorageType as Storage;
    use StorageUsageFamily as Family;

    match (family, storage_type) {
        (Family::SingleAz, Storage::Gp2) => Some("RDS:GP2-Storage"),
        (Family::SingleAz, Storage::Gp3) => Some("RDS:GP3-Storage"),
        (Family::SingleAz, Storage::Io1) => Some("RDS:PIOPS-Storage"),
        (Family::SingleAz, Storage::Io2) => Some("RDS:PIOPS-Storage-IO2"),
        (Family::SingleAz, Storage::Magnetic) => Some("RDS:StorageUsage"),
        (Family::SqlServerMirror, Storage::Gp2) => Some("RDS:Mirror-GP2-Storage"),
        (Family::SqlServerMirror, Storage::Gp3) => Some("RDS:Mirror-GP3-Storage"),
        (Family::SqlServerMirror, Storage::Io1) => Some("RDS:Mirror-PIOPS-Storage"),
        (Family::SqlServerMirror, Storage::Io2) => Some("RDS:Mirror-PIOPS-Storage-IO2"),
        (Family::SqlServerMirror, Storage::Magnetic) => Some("RDS:Mirror-StorageUsage"),
        (Family::MultiAz, Storage::Gp2) => Some("RDS:Multi-AZ-GP2-Storage"),
        (Family::MultiAz, Storage::Gp3) => Some("RDS:Multi-AZ-GP3-Storage"),
        (Family::MultiAz, Storage::Io1) => Some("RDS:Multi-AZ-PIOPS-Storage"),
        (Family::MultiAz, Storage::Io2) => Some("RDS:Multi-AZ-PIOPS-Storage-IO2"),
        (Family::MultiAz, Storage::Magnetic) => Some("RDS:Multi-AZ-StorageUsage"),
        (Family::MultiAzCluster, Storage::Gp3) => Some("RDS:Multi-AZCluster-GP3-Storage"),
        (Family::MultiAzCluster, Storage::Io1) => Some("RDS:Multi-AZCluster-PIOPS-Storage"),
        (Family::MultiAzCluster, Storage::Io2) => Some("RDS:Multi-AZCluster-PIOPS-Storage-IO2"),
        (Family::Aurora, Storage::Aurora) => Some("Aurora:StorageUsage"),
        (Family::Aurora, Storage::AuroraIoOptimized) => Some("Aurora:IO-OptimizedStorageUsage"),
        _ => None,
    }
}

#[cfg(not(inventory_verus))]
fn storage_offer(
    storage_type: StorageType,
    engine: DatabaseEngine,
    deployment: Deployment,
) -> Option<StorageOffer> {
    use DatabaseEngine as Engine;
    use StorageType as Storage;
    use StorageUsageFamily as Family;

    let is_aurora = matches!(engine, Engine::AuroraMySql | Engine::AuroraPostgres);
    let (deployment_option, family) = match deployment {
        Deployment::Instance if !is_aurora => ("Single-AZ", Family::SingleAz),
        Deployment::MultiAzInstance if engine == Engine::SqlServer => {
            ("Multi-AZ (SQL Server Mirror)", Family::SqlServerMirror)
        }
        Deployment::MultiAzInstance if !is_aurora => ("Multi-AZ", Family::MultiAz),
        Deployment::MultiAzCluster if matches!(engine, Engine::MySql | Engine::Postgres) => {
            ("Multi-AZ (readable standbys)", Family::MultiAzCluster)
        }
        Deployment::Aurora if is_aurora => ("Single-AZ", Family::Aurora),
        Deployment::Instance
        | Deployment::MultiAzInstance
        | Deployment::MultiAzCluster
        | Deployment::Aurora => return None,
    };
    let database_engine = match (engine, storage_type) {
        (Engine::AuroraMySql, Storage::Aurora) => "Any",
        _ => engine.indexed(),
    };
    Some(StorageOffer {
        usage_type: storage_usage_type(storage_type, family)?,
        database_engine,
        deployment_option,
    })
}

#[cfg(not(inventory_verus))]
impl StorageOffer {
    fn matches(self, dimensions: &[(String, String)], region: &str) -> bool {
        let dimension = |name: &str| {
            dimensions
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.as_str())
        };
        dimension("regionCode") == Some(region)
            && dimension("usagetype")
                .and_then(|offered| offered.strip_suffix(self.usage_type))
                .is_some_and(|prefix| prefix.is_empty() || prefix.ends_with('-'))
            && dimension("databaseEngine") == Some(self.database_engine)
            && dimension("deploymentOption") == Some(self.deployment_option)
            && dimension("deploymentModel").is_none()
    }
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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpirySource {
    TemporaryCloneExpiresAtTag,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationInterval {
    pub started_at: i64,
    pub ended_at: i64,
    pub complete: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DependencyScope {
    pub resource_digest: [u8; 32],
    pub scope_digest: [u8; 32],
    pub observed_through: i64,
    pub complete: bool,
    pub dependent_count: u64,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpiryEvidence {
    pub expires_at: i64,
    pub observed_at: i64,
    pub observed_through: i64,
    pub source: ExpirySource,
}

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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceAdmissionFacts {
    pub resource_present: bool,
    pub region_present: bool,
    pub region_digest_matches: bool,
    pub storage_type_present: bool,
    pub database_engine_present: bool,
    pub deployment_present: bool,
    pub usage_type_present: bool,
    pub scope_present: bool,
    pub interval_present: bool,
    pub interval_valid: bool,
    pub scope_valid: bool,
    pub publication_resolved: bool,
    pub publication_not_after_interval: bool,
    pub rate_resolved: bool,
    pub effective_window_resolved: bool,
    pub effective_window_contains: bool,
    pub identity_matches: bool,
    pub source_date_within_interval: bool,
    pub rate_date_within_interval: bool,
    pub scaled_usd_exact: bool,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn price_admission_admitted_spec(facts: PriceAdmissionFacts) -> bool {
        facts.resource_present && facts.region_present && facts.region_digest_matches
            && facts.storage_type_present && facts.database_engine_present
            && facts.deployment_present && facts.usage_type_present && facts.scope_present
            && facts.interval_present && facts.interval_valid && facts.scope_valid
            && facts.publication_resolved && facts.publication_not_after_interval
            && facts.rate_resolved && facts.effective_window_resolved
            && facts.effective_window_contains && facts.identity_matches
            && facts.source_date_within_interval && facts.rate_date_within_interval
            && facts.scaled_usd_exact
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == price_admission_admitted_spec(facts),
))]
#[must_use]
pub fn price_admission_admitted(facts: PriceAdmissionFacts) -> bool {
    facts.resource_present
        && facts.region_present
        && facts.region_digest_matches
        && facts.storage_type_present
        && facts.database_engine_present
        && facts.deployment_present
        && facts.usage_type_present
        && facts.scope_present
        && facts.interval_present
        && facts.interval_valid
        && facts.scope_valid
        && facts.publication_resolved
        && facts.publication_not_after_interval
        && facts.rate_resolved
        && facts.effective_window_resolved
        && facts.effective_window_contains
        && facts.identity_matches
        && facts.source_date_within_interval
        && facts.rate_date_within_interval
        && facts.scaled_usd_exact
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == price_admission_admitted_spec(facts),
    match result {
        Some(price) => price.resource_digest_spec() == resource_digest
            && price.region_digest_spec() == region_digest
            && price.source_digest_spec() == source_digest
            && price.source_date_spec() == source_date
            && price.effective_date_spec() == effective_date
            && price.effective_at_spec() == effective_at
            && price.effective_until_spec() == effective_until
            && price.storage_type_spec() == storage_type
            && price.database_engine_spec() == database_engine
            && price.deployment_spec() == deployment
            && price.scope_digest_spec() == scope_digest
            && price.rate_spec() == Some(usd_micros_per_unit)
            && price.identity_verified_spec()
            && price.currency_spec() == [85u8, 83u8, 68u8]
            && price.unit_spec() == PriceUnit::GbMonth,
        None => true,
    },
))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn price_evidence_if_admitted(
    facts: PriceAdmissionFacts,
    resource_digest: [u8; 32],
    region_digest: [u8; 32],
    source_digest: [u8; 32],
    source_date: (u16, u8, u8),
    effective_date: (u16, u8, u8),
    effective_at: i64,
    effective_until: Option<i64>,
    storage_type: StorageType,
    database_engine: DatabaseEngine,
    deployment: Deployment,
    scope_digest: [u8; 32],
    usd_micros_per_unit: i128,
) -> Option<PriceEvidence> {
    if price_admission_admitted(facts) {
        Some(construct_admitted_price_evidence(
            resource_digest,
            region_digest,
            source_digest,
            source_date,
            effective_date,
            effective_at,
            effective_until,
            storage_type,
            database_engine,
            deployment,
            scope_digest,
            usd_micros_per_unit,
        ))
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.resource_digest_spec() == resource_digest,
    result.region_digest_spec() == region_digest,
    result.source_digest_spec() == source_digest,
    result.source_date_spec() == source_date,
    result.effective_date_spec() == effective_date,
    result.effective_at_spec() == effective_at,
    result.effective_until_spec() == effective_until,
    result.identity_verified_spec(),
    result.currency_spec() == [85u8, 83u8, 68u8],
    result.storage_type_spec() == storage_type,
    result.database_engine_spec() == database_engine,
    result.deployment_spec() == deployment,
    result.scope_digest_spec() == scope_digest,
    result.unit_spec() == PriceUnit::GbMonth,
    result.rate_spec() == Some(usd_micros_per_unit),
))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn construct_admitted_price_evidence(
    resource_digest: [u8; 32],
    region_digest: [u8; 32],
    source_digest: [u8; 32],
    source_date: (u16, u8, u8),
    effective_date: (u16, u8, u8),
    effective_at: i64,
    effective_until: Option<i64>,
    storage_type: StorageType,
    database_engine: DatabaseEngine,
    deployment: Deployment,
    scope_digest: [u8; 32],
    usd_micros_per_unit: i128,
) -> PriceEvidence {
    PriceEvidence {
        resource_digest,
        region_digest,
        source_digest,
        source_date,
        effective_date,
        effective_at,
        effective_until,
        identity_verified: true,
        currency: [85u8, 83u8, 68u8],
        storage_type,
        database_engine,
        deployment,
        scope_digest,
        unit: PriceUnit::GbMonth,
        usd_micros_per_unit: Some(usd_micros_per_unit),
    }
}

#[cfg(not(inventory_verus))]
fn scope_admission(
    resource_digest: Option<[u8; 32]>,
    scope: Option<DependencyScope>,
    interval: Option<ObservationInterval>,
) -> (bool, bool) {
    let interval_valid = interval.is_some_and(|inner_interval| {
        flux_core::observation_interval_valid(
            inner_interval.started_at,
            inner_interval.ended_at,
            inner_interval.complete,
        ) && scope.is_some_and(|item_scope| {
            item_scope.observed_through >= inner_interval.ended_at
                && !digest_is_zero(item_scope.scope_digest)
        })
    });
    let resource_matches = resource_digest
        .zip(scope)
        .is_some_and(|(resource, inner_scope)| {
            inner_scope.complete
                && inner_scope.resource_digest == resource
                && inner_scope.dependent_count == 0
        });
    (interval_valid, interval_valid && resource_matches)
}

#[cfg(not(inventory_verus))]
fn publication_admission(
    index: &crate::prices::p02::PriceIndex,
    interval_end: Option<i64>,
) -> (bool, bool) {
    let publication_at = PriceInstant::parse(index.publication_timestamp()).ok();
    let publication_timestamp = publication_at.and_then(price_instant_unix_timestamp);
    let publication_resolved = publication_timestamp.is_some();
    let publication_not_after_interval = publication_timestamp
        .zip(interval_end)
        .is_some_and(|(publication, ended_at)| publication <= ended_at);
    (publication_resolved, publication_not_after_interval)
}

#[cfg(not(inventory_verus))]
fn resolved_effective_window(rate: &IndexedRate) -> (Option<i64>, Option<i64>, bool) {
    let effective_interval = rate.effective_interval();
    let starts_at = price_instant_unix_timestamp(effective_interval.starts_at());
    let ends_at = match effective_interval.ends_at() {
        Some(instant) => price_instant_unix_timestamp(instant).map(Some),
        None => Some(None),
    };
    let resolved = starts_at.is_some() && ends_at.is_some();
    (starts_at, ends_at.flatten(), resolved)
}

#[cfg(not(inventory_verus))]
fn resolved_term_and_date_match(
    resolved_rate: &IndexedRate,
    rate: Rate,
    source_date: crate::prices::p01::PriceDate,
) -> bool {
    resolved_rate.term_type() == "OnDemand"
        && resolved_rate.effective_interval().starts_at().date() == rate.rate_date()
        && effective_date_not_after_source(
            (
                rate.rate_date().year(),
                rate.rate_date().month(),
                rate.rate_date().day(),
            ),
            (source_date.year(), source_date.month(), source_date.day()),
        )
}

#[cfg(not(inventory_verus))]
fn observation_dates_within_interval(
    source_date: crate::prices::p01::PriceDate,
    rate: Option<Rate>,
    interval_end: Option<i64>,
) -> (bool, bool) {
    let source_date_within_interval =
        interval_end.is_some_and(|ended_at| date_is_at_or_before_interval(source_date, ended_at));
    let rate_date_within_interval = rate
        .zip(interval_end)
        .is_some_and(|(inner_rate, ended_at)| {
            date_is_at_or_before_interval(inner_rate.rate_date(), ended_at)
        });
    (source_date_within_interval, rate_date_within_interval)
}

impl PriceEvidence {
    #[cfg(not(inventory_verus))]
    pub fn from_resolved_rate(
        evidence: RdsEvidence,
        region: &Region,
        resolved: ResolvedRate<'_>,
    ) -> Option<Self> {
        let resource_digest = evidence.resource_digest;
        let region_digest = evidence.region_digest;
        let expected_region: [u8; 32] = Sha256::digest(region.as_str().as_bytes()).into();
        let region_digest_matches = region_digest.is_some_and(|digest| digest == expected_region);
        let storage_type = evidence.storage_type;
        let database_engine = evidence.database_engine;
        let deployment = evidence.deployment;
        let storage_offer = storage_type.zip(database_engine).zip(deployment).and_then(
            |((storage, engine), item_deployment)| storage_offer(storage, engine, item_deployment),
        );
        let scope = evidence.dependency_scope;
        let interval = evidence.observation;
        let (interval_valid, scope_valid) = scope_admission(resource_digest, scope, interval);
        let index = resolved.source();
        let offer = resolved.offer();
        let interval_end = interval.map(|inner_interval| inner_interval.ended_at);
        let (publication_resolved, publication_not_after_interval) =
            publication_admission(index, interval_end);
        let resolved_rate = resolved.rate();
        let rate = resolved_rate.as_rate();
        let rate_resolved = rate.is_some();
        let (effective_at, effective_until, effective_window_resolved) = match rate {
            Some(_) => resolved_effective_window(resolved_rate),
            None => (None, None, false),
        };
        let effective_window_contains =
            effective_at
                .zip(interval_end)
                .is_some_and(|(start, ended_at)| {
                    effective_window_contains_observation(start, effective_until, ended_at)
                });
        let identity_matches = resolved_identity_matches(
            index.region() == region,
            index.partition().accepts_region(region.as_str()),
            offer.product_family() == Some("Database Storage"),
            storage_offer
                .is_some_and(|expected| expected.matches(offer.dimensions(), region.as_str())),
            rate.is_some_and(|item_rate| {
                resolved_term_and_date_match(resolved_rate, item_rate, index.source_date())
            }),
            rate.is_some_and(|item_rate| item_rate.unit() == Unit::GBMonth),
            rate.is_some_and(|item_rate| item_rate.amount().currency() == Currency::USD),
        );
        let (source_date_within_interval, rate_date_within_interval) =
            observation_dates_within_interval(index.source_date(), rate, interval_end);
        let scaled_usd = rate.map(|inner_rate| inner_rate.amount().scaled_units());
        let scaled_usd_exact = scaled_usd.is_some_and(flux_core::scaled_usd_is_exact);
        let admission = PriceAdmissionFacts {
            resource_present: resource_digest.is_some(),
            region_present: region_digest.is_some(),
            region_digest_matches,
            storage_type_present: storage_type.is_some(),
            database_engine_present: database_engine.is_some(),
            deployment_present: deployment.is_some(),
            usage_type_present: storage_offer.is_some(),
            scope_present: scope.is_some(),
            interval_present: interval.is_some(),
            interval_valid,
            scope_valid,
            publication_resolved,
            publication_not_after_interval,
            rate_resolved,
            effective_window_resolved,
            effective_window_contains,
            identity_matches,
            source_date_within_interval,
            rate_date_within_interval,
            scaled_usd_exact,
        };
        let resolved_resource_digest = resource_digest?;
        let resolved_storage_type = storage_type?;
        let resolved_database_engine = database_engine?;
        let resolved_deployment = deployment?;
        let resolved_scope = scope?;
        if !price_admission_admitted(admission) {
            return None;
        }
        let resolved_rate_2 = rate?;
        let resolved_effective_at = effective_at?;
        let resolved_scaled_usd = scaled_usd?;
        let usd_micros_per_unit = resolved_scaled_usd / 10_000;
        price_evidence_if_admitted(
            admission,
            resolved_resource_digest,
            expected_region,
            *index.source_sha256(),
            (
                index.source_date().year(),
                index.source_date().month(),
                index.source_date().day(),
            ),
            (
                resolved_rate_2.rate_date().year(),
                resolved_rate_2.rate_date().month(),
                resolved_rate_2.rate_date().day(),
            ),
            resolved_effective_at,
            effective_until,
            resolved_storage_type,
            resolved_database_engine,
            resolved_deployment,
            resolved_scope.scope_digest,
            usd_micros_per_unit,
        )
    }
}

#[cfg(not(inventory_verus))]
fn price_instant_unix_timestamp(instant: PriceInstant) -> Option<i64> {
    let date = instant.date();
    let month = time::Month::try_from(date.month()).ok()?;
    let converted_date =
        time::Date::from_calendar_date(i32::from(date.year()), month, date.day()).ok()?;
    converted_date
        .midnight()
        .assume_utc()
        .unix_timestamp()
        .checked_add(i64::from(instant.second_of_day()))
}

#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(effective_window_contains_observation_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == effective_window_contains_observation_spec(start, end, observation),
))]
fn effective_window_contains_observation(start: i64, end: Option<i64>, observation: i64) -> bool {
    start <= observation && effective_interval_covers_observation(end, observation)
}

#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(effective_date_not_after_source_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == effective_date_not_after_source_spec(effective, source),
))]
pub(crate) fn effective_date_not_after_source(
    effective: (u16, u8, u8),
    source: (u16, u8, u8),
) -> bool {
    effective.0 < source.0
        || (effective.0 == source.0 && effective.1 < source.1)
        || (effective.0 == source.0 && effective.1 == source.1 && effective.2 <= source.2)
}

#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(resolved_identity_matches_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == resolved_identity_matches_spec(region_matches, partition_matches, product_matches,
        dimensions_match, term_matches, unit_matches, currency_matches),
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
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == self.identity_verified_spec(),
    ))]
    fn identity_verified_for_verus(self) -> bool {
        let result = self.identity_verified;
        #[cfg(inventory_verus)]
        proof! {
            reveal(PriceEvidence::identity_verified_spec);
            assert(result == self.identity_verified_spec());
        }
        result
    }
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn source_digest(self) -> [u8; 32] {
        self.source_digest
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == self.source_digest_spec(),
    ))]
    fn source_digest_for_verus(self) -> [u8; 32] {
        let result = self.source_digest;
        #[cfg(inventory_verus)]
        proof! {
            reveal(PriceEvidence::source_digest_spec);
            assert(result == self.source_digest_spec());
        }
        result
    }

    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn resource_digest(self) -> [u8; 32] {
        self.resource_digest
    }
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn region_digest(self) -> [u8; 32] {
        self.region_digest
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == self.scope_digest_spec(),
    ))]
    #[must_use]
    pub fn scope_digest(self) -> [u8; 32] {
        let result = self.scope_digest;
        #[cfg(inventory_verus)]
        proof! {
            reveal(PriceEvidence::scope_digest_spec);
            assert(result == self.scope_digest_spec());
        }
        result
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == self.resource_digest_spec(),
    ))]
    fn resource_digest_for_verus(self) -> [u8; 32] {
        let result = self.resource_digest;
        #[cfg(inventory_verus)]
        proof! {
            reveal(PriceEvidence::resource_digest_spec);
            assert(result == self.resource_digest_spec());
        }
        result
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == self.source_date_spec(),
    ))]
    fn source_date_for_verus(self) -> (u16, u8, u8) {
        let result = self.source_date;
        #[cfg(inventory_verus)]
        proof! {
            reveal(PriceEvidence::source_date_spec);
            assert(result == self.source_date_spec());
        }
        result
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == self.effective_date_spec(),
    ))]
    fn effective_date_for_verus(self) -> (u16, u8, u8) {
        let result = self.effective_date;
        #[cfg(inventory_verus)]
        proof! {
            reveal(PriceEvidence::effective_date_spec);
            assert(result == self.effective_date_spec());
        }
        result
    }
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn source_date(self) -> (u16, u8, u8) {
        self.source_date
    }
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn effective_date(self) -> (u16, u8, u8) {
        self.effective_date
    }
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn effective_at(self) -> i64 {
        self.effective_at
    }

    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn effective_until(self) -> Option<i64> {
        self.effective_until
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == self.currency_spec(),
    ))]
    fn currency_for_verus(self) -> [u8; 3] {
        let result = self.currency;
        #[cfg(inventory_verus)]
        proof! {
            reveal(PriceEvidence::currency_spec);
            assert(result == self.currency_spec());
        }
        result
    }
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn currency(self) -> [u8; 3] {
        self.currency
    }
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn storage_type(self) -> StorageType {
        self.storage_type
    }
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn database_engine(self) -> DatabaseEngine {
        self.database_engine
    }
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn deployment(self) -> Deployment {
        self.deployment
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == self.unit_spec(),
    ))]
    fn unit_for_verus(self) -> PriceUnit {
        let result = self.unit;
        #[cfg(inventory_verus)]
        proof! {
            reveal(PriceEvidence::unit_spec);
            assert(result == self.unit_spec());
        }
        result
    }
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn unit(self) -> PriceUnit {
        self.unit
    }
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn usd_micros_per_unit(self) -> Option<i128> {
        self.usd_micros_per_unit
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == resource_bound_spec(self, evidence),
    ))]
    #[must_use]
    pub fn resource_bound_to(self, evidence: RdsEvidence) -> bool {
        let result = match evidence.resource_digest {
            Some(digest) => array_equals(digest, self.resource_digest),
            None => false,
        };
        #[cfg(inventory_verus)]
        proof! {
            reveal(resource_bound_spec);
            if let Some(digest) = evidence.resource_digest {
                assert(array_eq_spec(digest, self.resource_digest) ==> digest == self.resource_digest);
            }
            assert(result == resource_bound_spec(self, evidence));
        }
        result
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == region_bound_spec(self, evidence),
    ))]
    #[must_use]
    pub fn region_bound_to(self, evidence: RdsEvidence) -> bool {
        let result = match evidence.region_digest {
            Some(digest) => array_equals(digest, self.region_digest),
            None => false,
        };
        #[cfg(inventory_verus)]
        proof! {
            reveal(region_bound_spec);
            if let Some(digest) = evidence.region_digest {
                assert(array_eq_spec(digest, self.region_digest) ==> digest == self.region_digest);
            }
            assert(result == region_bound_spec(self, evidence));
        }
        result
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == scope_digest_bound_spec(self, scope),
    ))]
    fn scope_digest_bound(self, scope: DependencyScope) -> bool {
        let scope_digest = self.scope_digest();
        let resource_digest = self.resource_digest_for_verus();
        let scope_matches = array_equals(scope.scope_digest, scope_digest);
        let resource_matches = array_equals(scope.resource_digest, resource_digest);
        let result = scope_matches && resource_matches;
        #[cfg(inventory_verus)]
        proof! {
            reveal(scope_digest_bound_spec);
            reveal(PriceEvidence::scope_digest_spec);
            reveal(PriceEvidence::resource_digest_spec);
            assert(scope_digest == self.scope_digest_spec());
            assert(resource_digest == self.resource_digest_spec());
            assert(scope_matches == array_eq_spec(scope.scope_digest, scope_digest));
            assert(resource_matches == array_eq_spec(scope.resource_digest, resource_digest));
            assert(result
                == (array_eq_spec(scope.scope_digest, scope_digest)
                    && array_eq_spec(scope.resource_digest, resource_digest)));
            assert(result == scope_digest_bound_spec(self, scope));
        }
        result
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == scope_bound_spec(self, evidence),
    ))]
    #[must_use]
    pub fn exact_scope_bound_to(self, evidence: RdsEvidence) -> bool {
        match evidence.dependency_scope {
            Some(scope) => {
                let result = self.scope_digest_bound(scope);
                #[cfg(inventory_verus)]
                proof! {
                    reveal(scope_bound_spec);
                    assert(result == scope_bound_spec(self, evidence));
                }
                result
            }
            None => {
                let result = false;
                #[cfg(inventory_verus)]
                proof! {
                    reveal(scope_bound_spec);
                    assert(result == scope_bound_spec(self, evidence));
                }
                result
            }
        }
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == self.effective_at_observation_spec(observed_at),
    ))]
    #[must_use]
    pub fn effective_at_observation(self, observed_at: i64) -> bool {
        self.effective_at <= observed_at
            && match self.effective_until {
                Some(end) => observed_at < end,
                None => true,
            }
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == quote_metadata_valid_spec(self),
    ))]
    #[must_use]
    pub fn quote_metadata_valid(self) -> bool {
        let identity_valid = self.identity_verified_for_verus();
        let currency = self.currency_for_verus();
        let unit = self.unit_for_verus();
        let source_digest = self.source_digest_for_verus();
        let source_date = self.source_date_for_verus();
        let effective_date = self.effective_date_for_verus();
        let currency_matches = array_equals(currency, [85u8, 83u8, 68u8]);
        let unit_matches = price_unit_is_gb_month(unit);
        let source_digest_nonzero = !digest_is_zero(source_digest);
        let source_date_present = source_date.0 != 0 || source_date.1 != 0 || source_date.2 != 0;
        let effective_date_present =
            effective_date.0 != 0 || effective_date.1 != 0 || effective_date.2 != 0;
        let date_order_valid = effective_date_not_after_source(effective_date, source_date);
        let result = identity_valid
            && currency_matches
            && unit_matches
            && source_digest_nonzero
            && source_date_present
            && effective_date_present
            && date_order_valid;
        #[cfg(inventory_verus)]
        proof! {
            reveal(quote_metadata_valid_spec);
            reveal(PriceEvidence::identity_verified_spec);
            reveal(PriceEvidence::currency_spec);
            reveal(PriceEvidence::unit_spec);
            reveal(PriceEvidence::source_digest_spec);
            reveal(PriceEvidence::source_date_spec);
            reveal(PriceEvidence::effective_date_spec);
            reveal(digest_is_zero_spec);
            reveal(effective_date_not_after_source_spec);
            assert(identity_valid == self.identity_verified_spec());
            assert(currency == self.currency_spec());
            assert(currency_matches == array_eq_spec(currency, [85u8, 83u8, 68u8]));
            assert(unit == self.unit_spec());
            reveal(price_unit_is_gb_month_spec);
            assert(unit_matches == price_unit_is_gb_month_spec(unit));
            assert(source_digest == self.source_digest_spec());
            assert(source_date == self.source_date_spec());
            assert(effective_date == self.effective_date_spec());
            assert(source_digest_nonzero == !digest_is_zero_spec(source_digest));
            assert(source_date_present == (source_date != (0u16, 0u8, 0u8)));
            assert(effective_date_present == (effective_date != (0u16, 0u8, 0u8)));
            assert(date_order_valid == effective_date_not_after_source_spec(
                effective_date, source_date,
            ));
            assert(result
                == (identity_valid
                    && array_eq_spec(currency, [85u8, 83u8, 68u8])
                    && price_unit_is_gb_month_spec(unit)
                    && !digest_is_zero_spec(source_digest)
                    && source_date != (0u16, 0u8, 0u8)
                    && effective_date != (0u16, 0u8, 0u8)
                    && effective_date_not_after_source_spec(effective_date, source_date)));
            assert(result == quote_metadata_valid_spec(self));
        }
        result
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceUnit {
    GbMonth,
    Other,
}

#[cfg(not(inventory_verus))]
pub const EXPIRY_THRESHOLD_SECONDS: i64 = 24 * 60 * 60;
#[cfg(not(inventory_verus))]
pub const LOOKBACK_SECONDS: i64 = 30 * 24 * 60 * 60;

#[cfg(inventory_verus)]
verus! {
    pub const EXPIRY_THRESHOLD_SECONDS: i64 = 86_400;
    pub const LOOKBACK_SECONDS: i64 = 2_592_000;

    pub open spec fn clone_expiry_eligible_spec(expires_at: i64, now: i64) -> bool {
        expires_at as int <= now as int - EXPIRY_THRESHOLD_SECONDS as int
    }

    pub open spec fn effective_interval_covers_observation_spec(end: Option<i64>, observation: i64) -> bool {
        match end {
            Some(end) => observation < end,
            None => true,
        }
    }

    pub open spec fn effective_window_contains_observation_spec(start: i64, end: Option<i64>, observation: i64) -> bool {
        start <= observation && effective_interval_covers_observation_spec(end, observation)
    }

    pub closed spec fn storage_type_eq_spec(left: StorageType, right: StorageType) -> bool {
        match left {
            StorageType::Gp2 => match right { StorageType::Gp2 => true, _ => false },
            StorageType::Gp3 => match right { StorageType::Gp3 => true, _ => false },
            StorageType::Io1 => match right { StorageType::Io1 => true, _ => false },
            StorageType::Io2 => match right { StorageType::Io2 => true, _ => false },
            StorageType::Magnetic => match right { StorageType::Magnetic => true, _ => false },
            StorageType::Aurora => match right { StorageType::Aurora => true, _ => false },
            StorageType::AuroraIoOptimized => match right { StorageType::AuroraIoOptimized => true, _ => false },
        }
    }

    pub closed spec fn database_engine_matches_spec(
        observed: Option<DatabaseEngine>,
        expected: DatabaseEngine,
    ) -> bool {
        match observed {
            Some(observed_engine) => database_engine_eq_spec(observed_engine, expected),
            None => false,
        }
    }

    pub closed spec fn database_engine_eq_spec(left: DatabaseEngine, right: DatabaseEngine) -> bool {
        match left {
            DatabaseEngine::AuroraMySql => match right { DatabaseEngine::AuroraMySql => true, _ => false },
            DatabaseEngine::AuroraPostgres => match right { DatabaseEngine::AuroraPostgres => true, _ => false },
            DatabaseEngine::MySql => match right { DatabaseEngine::MySql => true, _ => false },
            DatabaseEngine::Postgres => match right { DatabaseEngine::Postgres => true, _ => false },
            DatabaseEngine::MariaDb => match right { DatabaseEngine::MariaDb => true, _ => false },
            DatabaseEngine::Oracle => match right { DatabaseEngine::Oracle => true, _ => false },
            DatabaseEngine::SqlServer => match right { DatabaseEngine::SqlServer => true, _ => false },
        }
    }

    pub closed spec fn deployment_matches_spec(
        observed: Option<Deployment>,
        expected: Deployment,
    ) -> bool {
        match observed {
            Some(observed_deployment) => deployment_eq_spec(observed_deployment, expected),
            None => false,
        }
    }

    pub closed spec fn deployment_eq_spec(left: Deployment, right: Deployment) -> bool {
        match left {
            Deployment::Instance => match right { Deployment::Instance => true, _ => false },
            Deployment::MultiAzInstance => match right { Deployment::MultiAzInstance => true, _ => false },
            Deployment::Aurora => match right { Deployment::Aurora => true, _ => false },
            Deployment::MultiAzCluster => match right { Deployment::MultiAzCluster => true, _ => false },
        }
    }

    pub closed spec fn resource_bound_spec(price: PriceEvidence, evidence: RdsEvidence) -> bool {
        evidence.resource_digest == Some(price.resource_digest)
    }

    pub closed spec fn region_bound_spec(price: PriceEvidence, evidence: RdsEvidence) -> bool {
        evidence.region_digest == Some(price.region_digest)
    }

    pub closed spec fn scope_digest_bound_spec(price: PriceEvidence, scope: DependencyScope) -> bool {
        array_eq_spec(scope.scope_digest, price.scope_digest_spec())
            && array_eq_spec(scope.resource_digest, price.resource_digest_spec())
    }

    pub closed spec fn scope_bound_spec(price: PriceEvidence, evidence: RdsEvidence) -> bool {
        match evidence.dependency_scope {
            Some(scope) => scope_digest_bound_spec(price, scope),
            None => false,
        }
    }

    pub closed spec fn quote_metadata_valid_spec(price: PriceEvidence) -> bool {
        price.identity_verified_spec() && array_eq_spec(price.currency_spec(), [85u8, 83u8, 68u8])
            && price_unit_is_gb_month_spec(price.unit_spec())
            && !digest_is_zero_spec(price.source_digest_spec())
            && price.source_date_spec() != (0u16, 0u8, 0u8)
            && price.effective_date_spec() != (0u16, 0u8, 0u8)
            && effective_date_not_after_source_spec(
                price.effective_date_spec(), price.source_date_spec(),
            )
    }

    pub open spec fn resolved_identity_matches_spec(
        region_matches: bool,
        partition_matches: bool,
        product_matches: bool,
        dimensions_match: bool,
        term_matches: bool,
        unit_matches: bool,
        currency_matches: bool,
    ) -> bool {
        region_matches && partition_matches && product_matches && dimensions_match
            && term_matches && unit_matches && currency_matches
    }

    pub open spec fn effective_date_not_after_source_spec(
        effective: (u16, u8, u8),
        source: (u16, u8, u8),
    ) -> bool {
        effective.0 < source.0
            || (effective.0 == source.0 && effective.1 < source.1)
            || (effective.0 == source.0 && effective.1 == source.1 && effective.2 <= source.2)
    }

    impl PriceEvidence {
        pub closed spec fn effective_at_observation_spec(self, observed_at: i64) -> bool {
            self.effective_at <= observed_at
                && effective_interval_covers_observation_spec(self.effective_until, observed_at)
        }

        pub closed spec fn identity_verified_spec(self) -> bool { self.identity_verified }
        pub closed spec fn resource_digest_spec(self) -> [u8; 32] { self.resource_digest }
        pub closed spec fn region_digest_spec(self) -> [u8; 32] { self.region_digest }
        pub closed spec fn unit_spec(self) -> PriceUnit { self.unit }
        pub closed spec fn storage_type_spec(self) -> StorageType { self.storage_type }
        pub closed spec fn currency_spec(self) -> [u8; 3] { self.currency }
        pub closed spec fn source_digest_spec(self) -> [u8; 32] { self.source_digest }
        pub closed spec fn source_date_spec(self) -> (u16, u8, u8) { self.source_date }
        pub closed spec fn effective_date_spec(self) -> (u16, u8, u8) { self.effective_date }
        pub closed spec fn effective_at_spec(self) -> i64 { self.effective_at }
        pub closed spec fn effective_until_spec(self) -> Option<i64> { self.effective_until }
    pub closed spec fn scope_digest_spec(self) -> [u8; 32] { self.scope_digest }
    pub closed spec fn database_engine_spec(self) -> DatabaseEngine { self.database_engine }
        pub closed spec fn deployment_spec(self) -> Deployment { self.deployment }
        pub closed spec fn rate_spec(self) -> Option<i128> { self.usd_micros_per_unit }

    }

    pub proof fn admitted_price_bindings_hold(
        evidence: RdsEvidence,
        price: PriceEvidence,
        scope: DependencyScope,
        storage: StorageType,
        engine: DatabaseEngine,
        deployment: Deployment,
    )
        requires
            evidence.storage_type == Some(storage),
            storage == price.storage_type_spec(),
            evidence.database_engine == Some(engine),
            engine == price.database_engine_spec(),
            evidence.deployment == Some(deployment),
            deployment == price.deployment_spec(),
            evidence.resource_digest == Some(price.resource_digest_spec()),
            evidence.region_digest == Some(price.region_digest_spec()),
            evidence.dependency_scope == Some(scope),
            scope.scope_digest == price.scope_digest_spec(),
            scope.resource_digest == price.resource_digest_spec(),
            price.identity_verified_spec(),
            array_eq_spec(price.currency_spec(), [85u8, 83u8, 68u8]),
            price.unit_spec() == PriceUnit::GbMonth,
            !digest_is_zero_spec(price.source_digest_spec()),
            price.source_date_spec() != (0u16, 0u8, 0u8),
            price.effective_date_spec() != (0u16, 0u8, 0u8),
            effective_date_not_after_source_spec(
                price.effective_date_spec(), price.source_date_spec(),
            ),
        ensures
            quote_metadata_valid_spec(price),
            resource_bound_spec(price, evidence),
            region_bound_spec(price, evidence),
            scope_bound_spec(price, evidence),
            storage_type_eq_spec(price.storage_type_spec(), storage),
            database_engine_matches_spec(evidence.database_engine, price.database_engine_spec()),
            deployment_matches_spec(evidence.deployment, price.deployment_spec()),
    {
        reveal(storage_type_eq_spec);
        reveal(database_engine_matches_spec);
        reveal(database_engine_eq_spec);
        reveal(deployment_matches_spec);
        reveal(deployment_eq_spec);
        reveal(quote_metadata_valid_spec);
        reveal(price_unit_is_gb_month_spec);
        reveal(resource_bound_spec);
        reveal(region_bound_spec);
        reveal(scope_bound_spec);
    }

    pub closed spec fn price_rate_spec(price: PriceEvidence) -> Option<i128> {
        price.usd_micros_per_unit
    }

    pub open spec fn no_savings_guidance_spec(evidence: RdsEvidence, observed_at: i64) -> Guidance {
        match evidence.deletion_protection {
            Some(true) => Guidance::BlockedByProtection,
            _ => match evidence.retention_until {
                Some(retention_until) if retention_until > observed_at => Guidance::BlockedByRetention,
                _ => Guidance::ReviewAndCleanupEligible,
            },
        }
    }

    #[verifier::opaque]
    pub open spec fn classify_trusted_price_evidence_spec(
        evidence: RdsEvidence,
        price: Option<PriceEvidence>,
    ) -> Classification {
        if evidence.kind != ResourceKind::TemporaryRdsClone {
            Classification::NotEligible
        } else { match evidence.resource_digest {
            None => Classification::NotAssessed(NotAssessedReason::MissingResourceIdentity),
            Some(resource_digest) => match evidence.region_digest {
                None => Classification::NotAssessed(NotAssessedReason::MissingRegion),
                Some(region) => match evidence.state {
                    None => Classification::NotAssessed(NotAssessedReason::MissingLifecycle),
                    Some(state) => if state != DbState::Available && state != DbState::Stopped { Classification::NotEligible }
                    else { match evidence.clone_marker {
                        None => Classification::NotAssessed(NotAssessedReason::MissingCloneMarker),
                        Some(marker) => if marker.source != CloneMarkerSource::TemporaryCloneTag {
                            Classification::NotAssessed(NotAssessedReason::MissingCloneMarker)
                        } else if !marker.is_temporary_clone {
                            Classification::NotEligible
                        } else { match marker.owner_confirmed_disposable {
                            None => Classification::NotAssessed(NotAssessedReason::MissingOwnerConfirmation),
                            Some(false) => Classification::NotEligible,
                            Some(true) => match evidence.expiry {
                            None => Classification::NotAssessed(NotAssessedReason::MissingExpiry),
                            Some(expiry) => if expiry.source != ExpirySource::TemporaryCloneExpiresAtTag {
                                Classification::NotAssessed(NotAssessedReason::MissingExpiry)
                            } else { match evidence.observation {
                                None => Classification::NotAssessed(NotAssessedReason::MissingObservationInterval),
                                Some(interval) => if !interval.complete || interval.started_at > interval.ended_at {
                                    Classification::NotAssessed(NotAssessedReason::InvalidObservationInterval)
                                } else if expiry.observed_at > interval.started_at
                                    || expiry.observed_through < interval.ended_at {
                                    Classification::NotAssessed(NotAssessedReason::IncompleteObservationCoverage)
                                } else if (interval.ended_at as int - interval.started_at as int) < LOOKBACK_SECONDS as int {
                                    Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
                                } else if !clone_expiry_eligible_spec(expiry.expires_at, interval.ended_at) {
                                    Classification::NotEligible
                                } else { match evidence.dependency_scope {
                                            None => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
                                            Some(scope) => if !scope.complete || scope.resource_digest != resource_digest
                                                || scope.observed_through < interval.ended_at
                                                || digest_is_zero_spec(scope.scope_digest) {
                                                Classification::NotAssessed(NotAssessedReason::InvalidDependencyScope)
                                            } else if scope.dependent_count != 0 { Classification::NotEligible }
                                            else { match evidence.allocated_storage_gib {
                                                None => Classification::NotAssessed(NotAssessedReason::MissingStorageQuantity),
                                                Some(quantity) => match evidence.storage_type {
                                                    None => Classification::NotAssessed(NotAssessedReason::MissingStorageType),
                                                    Some(storage_type) => if quantity <= 0 {
                                                        Classification::NotAssessed(NotAssessedReason::InvalidStorageQuantity)
                                                    } else { match evidence.deletion_protection {
                                                        None => Classification::NotAssessed(NotAssessedReason::MissingProtectionObservation),
                                                        Some(protected) => match evidence.retention_until {
                                                            None => Classification::NotAssessed(NotAssessedReason::MissingRetentionObservation),
                                                            Some(retention_until) => match price {
                                                                None => Classification::NotAssessed(NotAssessedReason::MissingPrice),
                                                                Some(price) => if !quote_metadata_valid_spec(price)
                                                                    || !resource_bound_spec(price, evidence)
                                                                    || !region_bound_spec(price, evidence)
                                                                    || !storage_type_eq_spec(price.storage_type_spec(), storage_type)
                                                                    || price.effective_at_spec() > interval.ended_at
                                                                    || !effective_interval_covers_observation_spec(price.effective_until_spec(), interval.ended_at)
                                                                    || !scope_bound_spec(price, evidence)
                                                                    || !database_engine_matches_spec(evidence.database_engine, price.database_engine_spec())
                                                                    || !deployment_matches_spec(evidence.deployment, price.deployment_spec()) {
                                                                    Classification::NotAssessed(NotAssessedReason::PriceBindingMismatch)
                                                                } else { match price.rate_spec() {
                                                                    None => Classification::NotAssessed(NotAssessedReason::MissingPrice),
                                                                    Some(rate) => if rate <= 0 { Classification::NotAssessed(NotAssessedReason::InvalidPrice) }
                                                                    else { Classification::FindingUnpriced {
                                                                        guidance: no_savings_guidance_spec(evidence, interval.ended_at),
                                                                        reason: NoSavingsReason::InstanceQuoteUnavailable,
                                                                    } }
                                                                } }
                                                            }
                                                        }
                                                    } }
                                                }
                                            } }
                                        } }
                                    } }
                            }
                        } } }
                    }
                }
            }
        } }
    }
}

#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(effective_interval_covers_observation_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == effective_interval_covers_observation_spec(end, observation),
))]
pub(crate) fn effective_interval_covers_observation(end: Option<i64>, observation: i64) -> bool {
    match end {
        Some(present_end) => observation < present_end,
        None => true,
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySpec {
    pub id: CheckId,
    pub eligible_kind: ResourceKind,
    pub aws_source: &'static str,
    pub quantity_unit: &'static str,
    pub evidenced_signal: &'static str,
    pub lookback_seconds: i64,
    pub exclusions: &'static str,
    pub remediation: &'static str,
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
    aws_source: "rds:DescribeDBClusters/DescribeDBInstances + owner expiry tag + complete child/replica scope",
    quantity_unit: "expiry days, instance-hours, GiB-month",
    evidenced_signal: "owner-confirmed disposable clone with expires_at <= observation time minus one day",
    lookback_seconds: LOOKBACK_SECONDS,
    exclusions: "live child or replica references and owner retention",
    remediation: "owner reviews exact remaining billed instance/storage quote; never auto-delete",
};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingResourceIdentity,
    MissingRegion,
    MissingLifecycle,
    MissingCloneMarker,
    MissingOwnerConfirmation,
    MissingExpiry,
    MissingObservationInterval,
    InvalidObservationInterval,
    IncompleteObservationCoverage,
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
    ConflictingDuplicateEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guidance {
    ReviewAndCleanupEligible,
    BlockedByProtection,
    BlockedByRetention,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoSavingsReason {
    InstanceQuoteUnavailable,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    FindingUnpriced {
        guidance: Guidance,
        reason: NoSavingsReason,
    },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(classify_trusted_price_evidence_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == classify_trusted_price_evidence_spec(evidence, price),
))]
#[must_use]
pub fn classify(evidence: RdsEvidence, price: Option<PriceEvidence>) -> Classification {
    match evidence.kind {
        ResourceKind::TemporaryRdsClone => {}
        ResourceKind::OtherRdsResource => {
            let result = Classification::NotEligible;
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_trusted_price_evidence_spec);
                assert(classify_trusted_price_evidence_spec(evidence, price)
                    == Classification::NotEligible);
                assert(classify_trusted_price_evidence_spec(evidence, price) == result);
            }
            return result;
        }
    }
    let resource = match evidence.resource_digest {
        Some(resource) => {
            let region = match evidence.region_digest {
                Some(region) => region,
                None => {
                    let result = Classification::NotAssessed(NotAssessedReason::MissingRegion);
                    #[cfg(inventory_verus)]
                    proof! {
                        assert(evidence.resource_digest == Some(resource));
                        assert(evidence.region_digest == None::<[u8; 32]>);
                        reveal(classify_trusted_price_evidence_spec);
                        assert(classify_trusted_price_evidence_spec(evidence, price) == result);
                    }
                    return result;
                }
            };
            (resource, region)
        }
        None => {
            let result = Classification::NotAssessed(NotAssessedReason::MissingResourceIdentity);
            #[cfg(inventory_verus)]
            proof! {
                assert(evidence.kind == ResourceKind::TemporaryRdsClone);
                assert(evidence.resource_digest == None::<[u8; 32]>);
                reveal(classify_trusted_price_evidence_spec);
                assert(classify_trusted_price_evidence_spec(evidence, price)
                    == Classification::NotAssessed(NotAssessedReason::MissingResourceIdentity));
                assert(classify_trusted_price_evidence_spec(evidence, price) == result);
            }
            return result;
        }
    };
    let Some(state) = evidence.state else {
        #[cfg(inventory_verus)]
        proof! {
            assert(evidence.state == None::<DbState>);
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price)
                == Classification::NotAssessed(NotAssessedReason::MissingLifecycle));
        }
        return Classification::NotAssessed(NotAssessedReason::MissingLifecycle);
    };
    match state {
        DbState::Available | DbState::Stopped => {}
        DbState::Creating | DbState::Modifying | DbState::Deleting => {
            let result = Classification::NotEligible;
            #[cfg(inventory_verus)]
            proof! {
                match evidence.state {
                    Some(observed_state) => assert(observed_state == state),
                    None => assert(false),
                }
                reveal(classify_trusted_price_evidence_spec);
                assert(classify_trusted_price_evidence_spec(evidence, price) == result);
            }
            return result;
        }
    }
    let Some(marker) = evidence.clone_marker else {
        #[cfg(inventory_verus)]
        proof! {
            match evidence.resource_digest {
                Some(resource_digest) => assert(resource_digest == resource.0),
                None => assert(false),
            }
            match evidence.region_digest {
                Some(region_digest) => assert(region_digest == resource.1),
                None => assert(false),
            }
            match evidence.state {
                Some(observed_state) => assert(observed_state == state),
                None => assert(false),
            }
            match evidence.clone_marker {
                None => {},
                Some(_) => assert(false),
            }
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price)
                == Classification::NotAssessed(NotAssessedReason::MissingCloneMarker));
        }
        return Classification::NotAssessed(NotAssessedReason::MissingCloneMarker);
    };
    match marker {
        CloneMarker {
            source: CloneMarkerSource::TemporaryCloneTag,
            is_temporary_clone: true,
            owner_confirmed_disposable: Some(true),
        } => {}
        CloneMarker {
            source: CloneMarkerSource::TemporaryCloneTag,
            is_temporary_clone: true,
            owner_confirmed_disposable: None,
        } => {
            #[cfg(inventory_verus)]
            proof! {
                assert(evidence.clone_marker == Some(marker));
                assert(marker.source == CloneMarkerSource::TemporaryCloneTag);
                assert(marker.is_temporary_clone);
                assert(marker.owner_confirmed_disposable == None::<bool>);
                reveal(classify_trusted_price_evidence_spec);
                assert(classify_trusted_price_evidence_spec(evidence, price)
                    == Classification::NotAssessed(NotAssessedReason::MissingOwnerConfirmation));
            }
            return Classification::NotAssessed(NotAssessedReason::MissingOwnerConfirmation);
        }
        CloneMarker {
            source: CloneMarkerSource::TemporaryCloneTag,
            is_temporary_clone: true,
            owner_confirmed_disposable: Some(false),
        } => {
            #[cfg(inventory_verus)]
            proof! {
                assert(evidence.resource_digest == Some(resource.0));
                assert(evidence.region_digest == Some(resource.1));
                assert(evidence.state == Some(state));
                assert(evidence.clone_marker == Some(marker));
                assert(marker.source == CloneMarkerSource::TemporaryCloneTag);
                assert(marker.is_temporary_clone);
                assert(marker.owner_confirmed_disposable == Some(false));
                reveal(classify_trusted_price_evidence_spec);
                assert(classify_trusted_price_evidence_spec(evidence, price) == Classification::NotEligible);
            }
            return Classification::NotEligible;
        }
        CloneMarker {
            source: CloneMarkerSource::TemporaryCloneTag,
            is_temporary_clone: false,
            owner_confirmed_disposable: _,
        } => {
            #[cfg(inventory_verus)]
            proof! {
                assert(evidence.resource_digest.is_some());
                assert(evidence.region_digest.is_some());
                assert(evidence.state.is_some());
                assert(evidence.clone_marker == Some(marker));
                assert(marker.source == CloneMarkerSource::TemporaryCloneTag);
                assert(!marker.is_temporary_clone);
                reveal(classify_trusted_price_evidence_spec);
                assert(classify_trusted_price_evidence_spec(evidence, price) == Classification::NotEligible);
            }
            return Classification::NotEligible;
        }
        CloneMarker {
            source: CloneMarkerSource::Other,
            is_temporary_clone: _,
            owner_confirmed_disposable: _,
        } => {
            #[cfg(inventory_verus)]
            proof! {
                match evidence.resource_digest {
                    Some(resource_digest) => assert(resource_digest == resource.0),
                    None => assert(false),
                }
                match evidence.region_digest {
                    Some(region_digest) => assert(region_digest == resource.1),
                    None => assert(false),
                }
                match evidence.state {
                    Some(observed_state) => assert(observed_state == state),
                    None => assert(false),
                }
                match evidence.clone_marker {
                    Some(observed_marker) => assert(observed_marker == marker),
                    None => assert(false),
                }
                assert(marker.source == CloneMarkerSource::Other);
                reveal(classify_trusted_price_evidence_spec);
                assert(classify_trusted_price_evidence_spec(evidence, price)
                    == Classification::NotAssessed(NotAssessedReason::MissingCloneMarker));
            }
            return Classification::NotAssessed(NotAssessedReason::MissingCloneMarker);
        }
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(evidence.clone_marker == Some(marker));
        assert(marker.source == CloneMarkerSource::TemporaryCloneTag);
        assert(marker.is_temporary_clone);
        assert(marker.owner_confirmed_disposable == Some(true));
    }
    let Some(expiry) = evidence.expiry else {
        #[cfg(inventory_verus)]
        proof! {
            match evidence.resource_digest {
                Some(resource_digest) => assert(resource_digest == resource.0),
                None => assert(false),
            }
            match evidence.region_digest {
                Some(region_digest) => assert(region_digest == resource.1),
                None => assert(false),
            }
            match evidence.state {
                Some(observed_state) => assert(observed_state == state),
                None => assert(false),
            }
            match evidence.clone_marker {
                Some(observed_marker) => assert(observed_marker == marker),
                None => assert(false),
            }
            assert(marker.source == CloneMarkerSource::TemporaryCloneTag);
            assert(marker.is_temporary_clone);
            assert(marker.owner_confirmed_disposable == Some(true));
            match evidence.expiry {
                None => {},
                Some(_) => assert(false),
            }
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price)
                == Classification::NotAssessed(NotAssessedReason::MissingExpiry));
        }
        return Classification::NotAssessed(NotAssessedReason::MissingExpiry);
    };
    match expiry {
        ExpiryEvidence {
            source: ExpirySource::TemporaryCloneExpiresAtTag,
            ..
        } => {}
        ExpiryEvidence {
            source: ExpirySource::Other,
            ..
        } => {
            #[cfg(inventory_verus)]
            proof! {
                match evidence.resource_digest {
                    Some(resource_digest) => assert(resource_digest == resource.0),
                    None => assert(false),
                }
                match evidence.region_digest {
                    Some(region_digest) => assert(region_digest == resource.1),
                    None => assert(false),
                }
                match evidence.state {
                    Some(observed_state) => assert(observed_state == state),
                    None => assert(false),
                }
                match evidence.clone_marker {
                    Some(observed_marker) => assert(observed_marker == marker),
                    None => assert(false),
                }
                assert(marker.source == CloneMarkerSource::TemporaryCloneTag);
                assert(marker.is_temporary_clone);
                assert(marker.owner_confirmed_disposable == Some(true));
                match evidence.expiry {
                    Some(observed_expiry) => assert(observed_expiry == expiry),
                    None => assert(false),
                }
                assert(expiry.source == ExpirySource::Other);
                reveal(classify_trusted_price_evidence_spec);
                assert(classify_trusted_price_evidence_spec(evidence, price)
                    == Classification::NotAssessed(NotAssessedReason::MissingExpiry));
            }
            return Classification::NotAssessed(NotAssessedReason::MissingExpiry);
        }
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(evidence.expiry == Some(expiry));
        assert(expiry.source == ExpirySource::TemporaryCloneExpiresAtTag);
    }
    let Some(interval) = evidence.observation else {
        #[cfg(inventory_verus)]
        proof! {
            assert(evidence.observation == None::<ObservationInterval>);
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price)
                == Classification::NotAssessed(NotAssessedReason::MissingObservationInterval));
        }
        return Classification::NotAssessed(NotAssessedReason::MissingObservationInterval);
    };
    if !flux_core::observation_interval_valid(
        interval.started_at,
        interval.ended_at,
        interval.complete,
    ) {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price)
                == Classification::NotAssessed(NotAssessedReason::InvalidObservationInterval));
        }
        return Classification::NotAssessed(NotAssessedReason::InvalidObservationInterval);
    }
    if expiry.observed_at > interval.started_at || expiry.observed_through < interval.ended_at {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price)
                == Classification::NotAssessed(NotAssessedReason::IncompleteObservationCoverage));
        }
        return Classification::NotAssessed(NotAssessedReason::IncompleteObservationCoverage);
    }
    if match interval.started_at.checked_add(LOOKBACK_SECONDS) {
        Some(minimum_end) => interval.ended_at < minimum_end,
        None => true,
    } {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price)
                == Classification::NotAssessed(NotAssessedReason::InsufficientLookback));
        }
        return Classification::NotAssessed(NotAssessedReason::InsufficientLookback);
    }
    if match interval.ended_at.checked_sub(EXPIRY_THRESHOLD_SECONDS) {
        Some(threshold) => expiry.expires_at > threshold,
        None => true,
    } {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price) == Classification::NotEligible);
        }
        return Classification::NotEligible;
    }
    let Some(scope) = evidence.dependency_scope else {
        #[cfg(inventory_verus)]
        proof! {
            assert(evidence.dependency_scope == None::<DependencyScope>);
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price)
                == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
        }
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    };
    if !scope.complete
        || !array_equals(scope.resource_digest, resource.0)
        || scope.observed_through < interval.ended_at
        || digest_is_zero(scope.scope_digest)
    {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_trusted_price_evidence_spec);
            assert(!array_eq_spec(scope.resource_digest, resource.0)
                ==> scope.resource_digest != resource.0);
            assert(classify_trusted_price_evidence_spec(evidence, price)
                == Classification::NotAssessed(NotAssessedReason::InvalidDependencyScope));
        }
        return Classification::NotAssessed(NotAssessedReason::InvalidDependencyScope);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(array_eq_spec(scope.resource_digest, resource.0)
            ==> scope.resource_digest == resource.0);
        assert(scope.resource_digest == resource.0);
    }
    if scope.dependent_count != 0 {
        #[cfg(inventory_verus)]
        proof! {
            assert(evidence.kind == ResourceKind::TemporaryRdsClone);
            assert(evidence.resource_digest == Some(resource.0));
            assert(evidence.region_digest == Some(resource.1));
            assert(evidence.state == Some(state));
            assert(evidence.clone_marker == Some(marker));
            assert(marker.source == CloneMarkerSource::TemporaryCloneTag);
            assert(marker.is_temporary_clone);
            assert(marker.owner_confirmed_disposable == Some(true));
            assert(evidence.expiry == Some(expiry));
            assert(expiry.source == ExpirySource::TemporaryCloneExpiresAtTag);
            assert(evidence.observation == Some(interval));
            assert(interval.complete);
            assert(interval.started_at <= interval.ended_at);
            assert(expiry.observed_at <= interval.started_at);
            assert(expiry.observed_through >= interval.ended_at);
            assert(clone_expiry_eligible_spec(expiry.expires_at, interval.ended_at));
            assert(evidence.dependency_scope == Some(scope));
            assert(scope.complete);
            assert(scope.resource_digest == resource.0);
            assert(scope.observed_through >= interval.ended_at);
            assert(!digest_is_zero_spec(scope.scope_digest));
            assert(scope.dependent_count != 0);
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price) == Classification::NotEligible);
        }
        return Classification::NotEligible;
    }
    let Some(quantity) = evidence.allocated_storage_gib else {
        #[cfg(inventory_verus)]
        proof! {
            assert(evidence.kind == ResourceKind::TemporaryRdsClone);
            assert(evidence.resource_digest == Some(resource.0));
            assert(evidence.region_digest == Some(resource.1));
            assert(evidence.state == Some(state));
            assert(evidence.clone_marker == Some(marker));
            assert(marker.source == CloneMarkerSource::TemporaryCloneTag);
            assert(marker.is_temporary_clone);
            assert(marker.owner_confirmed_disposable == Some(true));
            assert(evidence.expiry == Some(expiry));
            assert(expiry.source == ExpirySource::TemporaryCloneExpiresAtTag);
            assert(evidence.observation == Some(interval));
            assert(interval.complete);
            assert(interval.started_at <= interval.ended_at);
            assert(expiry.observed_at <= interval.started_at);
            assert(expiry.observed_through >= interval.ended_at);
            assert(clone_expiry_eligible_spec(expiry.expires_at, interval.ended_at));
            assert(evidence.dependency_scope == Some(scope));
            assert(scope.complete);
            assert(scope.resource_digest == resource.0);
            assert(scope.observed_through >= interval.ended_at);
            assert(!digest_is_zero_spec(scope.scope_digest));
            assert(scope.dependent_count == 0);
            assert(evidence.allocated_storage_gib == None::<i128>);
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price) == Classification::NotAssessed(NotAssessedReason::MissingStorageQuantity));
        }
        return Classification::NotAssessed(NotAssessedReason::MissingStorageQuantity);
    };
    let Some(storage_type) = evidence.storage_type else {
        #[cfg(inventory_verus)]
        proof! {
            assert(evidence.kind == ResourceKind::TemporaryRdsClone);
            assert(evidence.resource_digest == Some(resource.0));
            assert(evidence.region_digest == Some(resource.1));
            assert(evidence.state == Some(state));
            assert(evidence.clone_marker == Some(marker));
            assert(marker.source == CloneMarkerSource::TemporaryCloneTag);
            assert(marker.is_temporary_clone);
            assert(marker.owner_confirmed_disposable == Some(true));
            assert(evidence.expiry == Some(expiry));
            assert(expiry.source == ExpirySource::TemporaryCloneExpiresAtTag);
            assert(evidence.observation == Some(interval));
            assert(interval.complete);
            assert(interval.started_at <= interval.ended_at);
            assert(expiry.observed_at <= interval.started_at);
            assert(expiry.observed_through >= interval.ended_at);
            assert(clone_expiry_eligible_spec(expiry.expires_at, interval.ended_at));
            assert(evidence.dependency_scope == Some(scope));
            assert(scope.complete);
            assert(scope.resource_digest == resource.0);
            assert(scope.observed_through >= interval.ended_at);
            assert(!digest_is_zero_spec(scope.scope_digest));
            assert(scope.dependent_count == 0);
            assert(evidence.allocated_storage_gib == Some(quantity));
            assert(evidence.storage_type == None::<StorageType>);
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price)
                == Classification::NotAssessed(NotAssessedReason::MissingStorageType));
        }
        return Classification::NotAssessed(NotAssessedReason::MissingStorageType);
    };
    if quantity <= 0 {
        #[cfg(inventory_verus)]
        proof! {
            assert(evidence.kind == ResourceKind::TemporaryRdsClone);
            assert(evidence.resource_digest == Some(resource.0));
            assert(evidence.region_digest == Some(resource.1));
            assert(evidence.state == Some(state));
            assert(evidence.clone_marker == Some(marker));
            assert(marker.source == CloneMarkerSource::TemporaryCloneTag);
            assert(marker.is_temporary_clone);
            assert(marker.owner_confirmed_disposable == Some(true));
            assert(evidence.expiry == Some(expiry));
            assert(expiry.source == ExpirySource::TemporaryCloneExpiresAtTag);
            assert(evidence.observation == Some(interval));
            assert(interval.complete);
            assert(interval.started_at <= interval.ended_at);
            assert(expiry.observed_at <= interval.started_at);
            assert(expiry.observed_through >= interval.ended_at);
            assert(clone_expiry_eligible_spec(expiry.expires_at, interval.ended_at));
            assert(evidence.dependency_scope == Some(scope));
            assert(scope.complete);
            assert(scope.resource_digest == resource.0);
            assert(scope.observed_through >= interval.ended_at);
            assert(!digest_is_zero_spec(scope.scope_digest));
            assert(scope.dependent_count == 0);
            assert(evidence.allocated_storage_gib == Some(quantity));
            assert(quantity <= 0);
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price)
                == Classification::NotAssessed(NotAssessedReason::InvalidStorageQuantity));
        }
        return Classification::NotAssessed(NotAssessedReason::InvalidStorageQuantity);
    }
    let Some(protected) = evidence.deletion_protection else {
        #[cfg(inventory_verus)]
        proof! {
            assert(evidence.kind == ResourceKind::TemporaryRdsClone);
            assert(evidence.resource_digest == Some(resource.0));
            assert(evidence.region_digest == Some(resource.1));
            assert(evidence.state == Some(state));
            assert(evidence.clone_marker == Some(marker));
            assert(marker.source == CloneMarkerSource::TemporaryCloneTag);
            assert(marker.is_temporary_clone);
            assert(marker.owner_confirmed_disposable == Some(true));
            assert(evidence.expiry == Some(expiry));
            assert(expiry.source == ExpirySource::TemporaryCloneExpiresAtTag);
            assert(evidence.observation == Some(interval));
            assert(interval.complete);
            assert(interval.started_at <= interval.ended_at);
            assert(expiry.observed_at <= interval.started_at);
            assert(expiry.observed_through >= interval.ended_at);
            assert(clone_expiry_eligible_spec(expiry.expires_at, interval.ended_at));
            assert(evidence.dependency_scope == Some(scope));
            assert(scope.complete);
            assert(scope.resource_digest == resource.0);
            assert(scope.observed_through >= interval.ended_at);
            assert(!digest_is_zero_spec(scope.scope_digest));
            assert(scope.dependent_count == 0);
            assert(evidence.allocated_storage_gib == Some(quantity));
            assert(quantity > 0);
            assert(evidence.storage_type == Some(storage_type));
            assert(evidence.deletion_protection == None::<bool>);
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price)
                == Classification::NotAssessed(NotAssessedReason::MissingProtectionObservation));
        }
        return Classification::NotAssessed(NotAssessedReason::MissingProtectionObservation);
    };
    let Some(retention_until) = evidence.retention_until else {
        #[cfg(inventory_verus)]
        proof! {
            assert(evidence.kind == ResourceKind::TemporaryRdsClone);
            assert(evidence.resource_digest == Some(resource.0));
            assert(evidence.region_digest == Some(resource.1));
            assert(evidence.state == Some(state));
            assert(evidence.clone_marker == Some(marker));
            assert(marker.source == CloneMarkerSource::TemporaryCloneTag);
            assert(marker.is_temporary_clone);
            assert(marker.owner_confirmed_disposable == Some(true));
            assert(evidence.expiry == Some(expiry));
            assert(expiry.source == ExpirySource::TemporaryCloneExpiresAtTag);
            assert(evidence.observation == Some(interval));
            assert(interval.complete);
            assert(interval.started_at <= interval.ended_at);
            assert(expiry.observed_at <= interval.started_at);
            assert(expiry.observed_through >= interval.ended_at);
            assert(clone_expiry_eligible_spec(expiry.expires_at, interval.ended_at));
            assert(evidence.dependency_scope == Some(scope));
            assert(scope.complete);
            assert(scope.resource_digest == resource.0);
            assert(scope.observed_through >= interval.ended_at);
            assert(!digest_is_zero_spec(scope.scope_digest));
            assert(scope.dependent_count == 0);
            assert(evidence.allocated_storage_gib == Some(quantity));
            assert(quantity > 0);
            assert(evidence.storage_type == Some(storage_type));
            assert(evidence.deletion_protection == Some(protected));
            assert(evidence.retention_until == None::<i64>);
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price)
                == Classification::NotAssessed(NotAssessedReason::MissingRetentionObservation));
        }
        return Classification::NotAssessed(NotAssessedReason::MissingRetentionObservation);
    };
    let Some(present_price) = price else {
        #[cfg(inventory_verus)]
        proof! {
            assert(evidence.kind == ResourceKind::TemporaryRdsClone);
            assert(evidence.resource_digest == Some(resource.0));
            assert(evidence.region_digest == Some(resource.1));
            assert(evidence.state == Some(state));
            assert(evidence.clone_marker == Some(marker));
            assert(marker.source == CloneMarkerSource::TemporaryCloneTag);
            assert(marker.is_temporary_clone);
            assert(marker.owner_confirmed_disposable == Some(true));
            assert(evidence.expiry == Some(expiry));
            assert(expiry.source == ExpirySource::TemporaryCloneExpiresAtTag);
            assert(evidence.observation == Some(interval));
            assert(interval.complete);
            assert(interval.started_at <= interval.ended_at);
            assert(expiry.observed_at <= interval.started_at);
            assert(expiry.observed_through >= interval.ended_at);
            assert(clone_expiry_eligible_spec(expiry.expires_at, interval.ended_at));
            assert(evidence.dependency_scope == Some(scope));
            assert(scope.complete);
            assert(scope.resource_digest == resource.0);
            assert(scope.observed_through >= interval.ended_at);
            assert(!digest_is_zero_spec(scope.scope_digest));
            assert(scope.dependent_count == 0);
            assert(evidence.allocated_storage_gib == Some(quantity));
            assert(quantity > 0);
            assert(evidence.storage_type == Some(storage_type));
            assert(evidence.deletion_protection == Some(protected));
            assert(evidence.retention_until == Some(retention_until));
            assert(price.is_none());
            reveal(classify_trusted_price_evidence_spec);
            assert(classify_trusted_price_evidence_spec(evidence, price) == Classification::NotAssessed(NotAssessedReason::MissingPrice));
        }
        return Classification::NotAssessed(NotAssessedReason::MissingPrice);
    };
    let quote_valid = present_price.quote_metadata_valid();
    let resource_bound = present_price.resource_bound_to(evidence);
    let region_bound = present_price.region_bound_to(evidence);
    let exact_scope_bound_result = present_price.exact_scope_bound_to(evidence);
    let exact_scope_bound = exact_scope_bound_result;
    let price_storage_type_matches = storage_type_eq(present_price.storage_type, storage_type);
    let price_effective_at_observation = present_price.effective_at_observation(interval.ended_at);
    let price_scope_matches = exact_scope_bound;
    let price_engine_matches =
        database_engine_matches(evidence.database_engine, present_price.database_engine);
    let price_deployment_matches =
        deployment_matches(evidence.deployment, present_price.deployment);
    #[cfg(inventory_verus)]
    proof! {
        assert(quote_valid == quote_metadata_valid_spec(price));
        assert(resource_bound == resource_bound_spec(price, evidence));
        assert(region_bound == region_bound_spec(price, evidence));
        assert(price_scope_matches == scope_bound_spec(price, evidence));
        assert(price_effective_at_observation == price.effective_at_observation_spec(interval.ended_at));
        assert(price.storage_type == price.storage_type_spec());
        assert(price.effective_at == price.effective_at_spec());
        assert(price.effective_until == price.effective_until_spec());
        assert(price.database_engine == price.database_engine_spec());
        assert(price.deployment == price.deployment_spec());
        assert(price.usd_micros_per_unit == price.rate_spec());
    }
    let mismatch = !quote_valid
        || !resource_bound
        || !region_bound
        || !price_storage_type_matches
        || !price_effective_at_observation
        || !price_scope_matches
        || !price_engine_matches
        || !price_deployment_matches;
    #[cfg(inventory_verus)]
    proof! {
        reveal(storage_type_eq_spec);
        reveal(database_engine_matches_spec);
        reveal(database_engine_eq_spec);
        reveal(deployment_matches_spec);
        reveal(deployment_eq_spec);
        assert(price_storage_type_matches == storage_type_eq_spec(price.storage_type, storage_type));
        assert(price_storage_type_matches
            == storage_type_eq_spec(price.storage_type_spec(), storage_type));
        assert(price_engine_matches
            == database_engine_matches_spec(evidence.database_engine, price.database_engine));
        assert(price_engine_matches
            == database_engine_matches_spec(
                evidence.database_engine, price.database_engine_spec(),
            ));
        assert(price_deployment_matches
            == deployment_matches_spec(evidence.deployment, price.deployment));
        assert(price_deployment_matches
            == deployment_matches_spec(evidence.deployment, price.deployment_spec()));
        assert(quote_valid == quote_metadata_valid_spec(price));
        assert(resource_bound == resource_bound_spec(price, evidence));
        assert(region_bound == region_bound_spec(price, evidence));
        assert(price_scope_matches == scope_bound_spec(price, evidence));
        assert(price_effective_at_observation
            == price.effective_at_observation_spec(interval.ended_at));
        assert(mismatch == (!quote_metadata_valid_spec(price)
            || !resource_bound_spec(price, evidence)
            || !region_bound_spec(price, evidence)
            || !storage_type_eq_spec(price.storage_type_spec(), storage_type)
            || !price.effective_at_observation_spec(interval.ended_at)
            || !scope_bound_spec(price, evidence)
            || !database_engine_matches_spec(evidence.database_engine, price.database_engine_spec())
            || !deployment_matches_spec(evidence.deployment, price.deployment_spec())));
    }
    if mismatch {
        #[cfg(inventory_verus)]
        proof! {
            let result = Classification::NotAssessed(NotAssessedReason::PriceBindingMismatch);
            assert(evidence.kind == ResourceKind::TemporaryRdsClone);
            assert(evidence.resource_digest == Some(resource.0));
            assert(evidence.region_digest == Some(resource.1));
            assert(evidence.state == Some(state));
            assert(evidence.clone_marker == Some(marker));
            assert(marker.source == CloneMarkerSource::TemporaryCloneTag);
            assert(marker.is_temporary_clone);
            assert(marker.owner_confirmed_disposable == Some(true));
            assert(evidence.expiry == Some(expiry));
            assert(expiry.source == ExpirySource::TemporaryCloneExpiresAtTag);
            assert(evidence.observation == Some(interval));
            assert(interval.complete);
            assert(interval.started_at <= interval.ended_at);
            assert(expiry.observed_at <= interval.started_at);
            assert(expiry.observed_through >= interval.ended_at);
            assert(clone_expiry_eligible_spec(expiry.expires_at, interval.ended_at));
            assert(evidence.dependency_scope == Some(scope));
            assert(scope.complete);
            assert(scope.resource_digest == resource.0);
            assert(scope.observed_through >= interval.ended_at);
            assert(!digest_is_zero_spec(scope.scope_digest));
            assert(scope.dependent_count == 0);
            assert(evidence.allocated_storage_gib == Some(quantity));
            assert(quantity > 0);
            assert(evidence.storage_type == Some(storage_type));
            assert(evidence.deletion_protection == Some(protected));
            assert(evidence.retention_until == Some(retention_until));
            assert(price.storage_type == price.storage_type_spec());
            assert(price.database_engine == price.database_engine_spec());
            assert(price.deployment == price.deployment_spec());
            assert(mismatch);
            assert(!quote_valid || !resource_bound || !region_bound
                || !price_storage_type_matches || !price_effective_at_observation
                || !price_scope_matches || !price_engine_matches || !price_deployment_matches);
            reveal(classify_trusted_price_evidence_spec);
            reveal(quote_metadata_valid_spec);
            reveal(resource_bound_spec);
            reveal(region_bound_spec);
            reveal(scope_bound_spec);
            reveal(scope_digest_bound_spec);
            reveal(effective_interval_covers_observation_spec);
            assert(classify_trusted_price_evidence_spec(evidence, Some(price)) == result);
        }
        return Classification::NotAssessed(NotAssessedReason::PriceBindingMismatch);
    }
    let Some(rate) = present_price.usd_micros_per_unit else {
        #[cfg(inventory_verus)]
        proof! {
            let result = Classification::NotAssessed(NotAssessedReason::MissingPrice);
            assert(price.usd_micros_per_unit.is_none());
            assert(!mismatch);
            assert(quote_valid);
            assert(resource_bound);
            assert(region_bound);
            assert(price_storage_type_matches);
            assert(price_effective_at_observation);
            assert(price_scope_matches);
            assert(price_engine_matches);
            assert(price_deployment_matches);
            assert(quote_valid);
            assert(resource_bound);
            assert(region_bound);
            assert(price_storage_type_matches);
            assert(price_effective_at_observation);
            assert(price_scope_matches);
            assert(price_engine_matches);
            assert(price_deployment_matches);
            reveal(classify_trusted_price_evidence_spec);
            reveal(quote_metadata_valid_spec);
            reveal(resource_bound_spec);
            reveal(region_bound_spec);
            reveal(scope_bound_spec);
            reveal(scope_digest_bound_spec);
            reveal(effective_interval_covers_observation_spec);
            reveal(PriceEvidence::rate_spec);
            assert(classify_trusted_price_evidence_spec(evidence, Some(price)) == result);
        }
        return Classification::NotAssessed(NotAssessedReason::MissingPrice);
    };
    if rate <= 0 {
        #[cfg(inventory_verus)]
        proof! { reveal(classify_trusted_price_evidence_spec); assert(classify_trusted_price_evidence_spec(evidence, Some(price)) == Classification::NotAssessed(NotAssessedReason::InvalidPrice)); }
        return Classification::NotAssessed(NotAssessedReason::InvalidPrice);
    }
    let guidance = if protected {
        Guidance::BlockedByProtection
    } else if retention_until > interval.ended_at {
        Guidance::BlockedByRetention
    } else {
        Guidance::ReviewAndCleanupEligible
    };
    let result = Classification::FindingUnpriced {
        guidance,
        reason: NoSavingsReason::InstanceQuoteUnavailable,
    };
    #[cfg(inventory_verus)]
    proof! { reveal(classify_trusted_price_evidence_spec); assert(classify_trusted_price_evidence_spec(evidence, Some(price)) == result); }
    result
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentItem {
    pub check: CheckId,
    pub subject_digest: Option<[u8; 32]>,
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
#[must_use]
pub fn assess_batch(inputs: &[AssessmentInput]) -> Vec<AssessmentItem> {
    super::live_consumer::collect_bindings(
        inputs,
        |input| {
            input
                .evidence
                .resource_digest
                .ok_or_else(|| std::ptr::from_ref(input))
        },
        |input| {
            (
                AssessmentItem {
                    check: POLICY.id,
                    subject_digest: input.evidence.resource_digest,
                    evidence: Some(input.evidence),
                    price: input.price,
                    classification: classify(input.evidence, input.price),
                },
                false,
            )
        },
        |conflicted| *conflicted,
        |existing, conflicted, next, _| {
            if existing.evidence != next.evidence || existing.price != next.price {
                *conflicted = true;
                existing.evidence = None;
                existing.price = None;
                existing.classification =
                    Classification::NotAssessed(NotAssessedReason::ConflictingDuplicateEvidence);
            }
        },
    )
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsumerAssessment {
    items: Vec<AssessmentItem>,
    publication: Vec<AssessmentItem>,
}

#[cfg(not(inventory_verus))]
impl ConsumerAssessment {
    read_fields! {
        borrow items: &[AssessmentItem];
        borrow publication: &[AssessmentItem];
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn project_consumer(inputs: &[AssessmentInput]) -> ConsumerAssessment {
    let items = assess_batch(inputs);
    let mut publication = Vec::new();
    publication.extend(
        items
            .iter()
            .filter(|item| matches!(item.classification, Classification::FindingUnpriced { .. }))
            .copied(),
    );
    ConsumerAssessment { items, publication }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn assess_resolved_observation(
    evidence: RdsEvidence,
    region: &Region,
    resolved: Option<ResolvedRate<'_>>,
) -> ConsumerAssessment {
    let price = resolved.and_then(|rate| PriceEvidence::from_resolved_rate(evidence, region, rate));
    project_consumer(&[AssessmentInput { evidence, price }])
}

#[cfg(not(inventory_verus))]
pub mod consumer;

#[cfg(test)]
mod tests;
