use super::{
    e04::{ResourceEligibility, ScopeEvidence},
    estate::{EstateDisposition, EstateRecord},
};
use decision::AbsenceGate;
use inventory_core::inventory::{ResourceKey, ScopeKey, ScopeOutcome, TagCoverage, TagObservation};

mod decision;

pub const TAGS_FIELD: &str = "tags";
pub const DEFAULT_MAX_FIELD_AGE_MS: i64 = 86_400_000;
pub const MAX_FIELD_SOURCES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldCoverage {
    Complete,
    Partial,
    Failed,
    Unobserved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldIdentity<'a> {
    Tags,
    Named(&'a str),
}

impl<'a> FieldIdentity<'a> {
    #[must_use]
    pub fn as_str(self) -> &'a str {
        match self {
            Self::Tags => TAGS_FIELD,
            Self::Named(name) => name,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubjectFieldSource<'a> {
    pub resource: &'a ResourceKey,
    pub field: FieldIdentity<'a>,
    pub scope: &'a ScopeKey,
    pub coverage: FieldCoverage,
    pub observed_at_ms: i64,
    pub observation: &'a TagObservation,
    sweep_digest: Option<[u8; 32]>,
    scope_digest: Option<[u8; 32]>,
}

impl<'a> SubjectFieldSource<'a> {
    pub fn from_stored(
        resource: &'a ResourceKey,
        scope: &'a ScopeKey,
        observation: &'a TagObservation,
        stored: &inventory_read::model::StoredTagObservation,
    ) -> Result<Self, AbsenceReason> {
        let coverage = match (stored.coverage, observation.coverage()) {
            (TagCoverage::Complete, TagCoverage::Complete) => FieldCoverage::Complete,
            (TagCoverage::Partial, TagCoverage::Partial) => FieldCoverage::Partial,
            (TagCoverage::Failed, TagCoverage::Failed) => FieldCoverage::Failed,
            (TagCoverage::Unobserved, TagCoverage::Unobserved) => FieldCoverage::Unobserved,
            _ => return Err(AbsenceReason::ObservationMismatch),
        };
        if stored.observed_at_ms < 0
            || stored
                .last_complete_at_ms
                .is_some_and(|time| time < 0 || time > stored.observed_at_ms)
        {
            return Err(AbsenceReason::InvalidTime);
        }
        Ok(Self {
            resource,
            field: FieldIdentity::Tags,
            scope,
            coverage,
            observed_at_ms: stored.observed_at_ms,
            observation,
            sweep_digest: (!stored.sweep_id.is_empty())
                .then(|| *blake3::hash(stored.sweep_id.as_bytes()).as_bytes()),
            scope_digest: stored
                .scope_key
                .as_deref()
                .map(|bytes| *blake3::hash(bytes).as_bytes()),
        })
    }
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct ScopeCoverageSource<'a> {
        scope: &'a ScopeKey => value &ScopeKey,
        outcome: ScopeOutcome => value,
        sweep_digest: [u8; 32],
        observed_at_ms: i64 => value,
        last_complete_at_ms: Option<i64> => value,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreshnessWindow {
    as_of_ms: i64,
    maximum_age_ms: i64,
}

impl FreshnessWindow {
    pub fn new(as_of_ms: i64, maximum_age_ms: i64) -> Result<Self, AbsenceReason> {
        if as_of_ms < 0 || maximum_age_ms < 0 {
            return Err(AbsenceReason::InvalidTime);
        }
        Ok(Self {
            as_of_ms,
            maximum_age_ms,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemPresence {
    Present,
    Absent,
}

impl<'a> ScopeCoverageSource<'a> {
    pub fn new(
        scope: &'a ScopeKey,
        outcome: ScopeOutcome,
        sweep_id: &str,
        observed_at_ms: i64,
        last_complete_at_ms: Option<i64>,
    ) -> Result<Self, AbsenceReason> {
        if sweep_id.is_empty() {
            return Err(AbsenceReason::UnboundObservation);
        }
        if observed_at_ms < 0
            || last_complete_at_ms.is_some_and(|time| time < 0 || time > observed_at_ms)
        {
            return Err(AbsenceReason::InvalidTime);
        }
        Ok(Self {
            scope,
            outcome,
            sweep_digest: *blake3::hash(sweep_id.as_bytes()).as_bytes(),
            observed_at_ms,
            last_complete_at_ms,
        })
    }

    fn matches_sweep(&self, sweep_digest: &[u8; 32]) -> bool {
        self.sweep_digest == *sweep_digest
    }

    pub fn from_latest(
        scope: &'a ScopeKey,
        latest: &inventory_read::pg::LatestScopeObservation,
    ) -> Result<Self, AbsenceReason> {
        Self::new(
            scope,
            latest.outcome,
            &latest.sweep_id,
            latest.observed_at_ms,
            latest.last_complete_at_ms,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbsenceEvidence<'a> {
    pub resource: &'a ResourceKey,
    pub deployment: Option<&'a EstateRecord>,
    pub field_sources: &'a [SubjectFieldSource<'a>],
    pub scope_source: Option<&'a ScopeCoverageSource<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbsenceQuery<'s, 'r, 'a> {
    pub eligibility: ResourceEligibility,
    pub resource: &'a ResourceKey,
    pub observation: &'a TagObservation,
    pub expected_scope: &'a ScopeKey,
    pub scopes: &'s [&'r ScopeEvidence<'a>],
    pub evidence: Option<&'a AbsenceEvidence<'a>>,
    pub freshness: FreshnessWindow,
}

#[derive(Clone, Copy)]
struct ValidationEvidence<'s, 'r, 'a> {
    resource: &'a ResourceKey,
    observation: &'a TagObservation,
    expected_scope: &'a ScopeKey,
    scopes: &'s [&'r ScopeEvidence<'a>],
    absence: &'a AbsenceEvidence<'a>,
    deployment: &'a EstateRecord,
    freshness: FreshnessWindow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbsenceReason {
    IneligibleSubject,
    MissingDeployment,
    SubjectMismatch,
    ExcludedSubject,
    UnknownDeployment,
    DeploymentMismatch,
    MissingFieldSource,
    ConflictingFieldSources,
    FieldMismatch,
    UnboundObservation,
    SweepMismatch,
    UnrelatedFieldSource,
    TooManyFieldSources,
    ObservationMismatch,
    ScopeMismatch,
    MissingScope,
    MissingScopeObservation,
    ConflictingScope,
    IncompleteScope(ScopeOutcome),
    ItemPresent,
    PartialField,
    FailedField,
    UnobservedField,
    StaleField,
    InvalidTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbsenceDecision {
    Permit,
    Unknown(AbsenceReason),
}

#[must_use]
pub fn classify_item_absence(
    resource: &ResourceKey,
    expected_scope: &ScopeKey,
    presence: ItemPresence,
    scope_source: Option<&ScopeCoverageSource<'_>>,
    freshness: FreshnessWindow,
) -> AbsenceDecision {
    if presence == ItemPresence::Present {
        return AbsenceDecision::Unknown(AbsenceReason::ItemPresent);
    }
    if expected_scope.account() != &resource.account || expected_scope.region() != &resource.region
    {
        return AbsenceDecision::Unknown(AbsenceReason::ScopeMismatch);
    }
    let Some(source) = scope_source else {
        return AbsenceDecision::Unknown(AbsenceReason::MissingScopeObservation);
    };
    if source.scope != expected_scope {
        return AbsenceDecision::Unknown(AbsenceReason::ScopeMismatch);
    }
    if source.outcome != ScopeOutcome::Complete {
        return AbsenceDecision::Unknown(AbsenceReason::IncompleteScope(source.outcome));
    }
    let Some(last_complete_at_ms) = source.last_complete_at_ms else {
        return AbsenceDecision::Unknown(AbsenceReason::MissingScopeObservation);
    };
    for observed_at_ms in [source.observed_at_ms, last_complete_at_ms] {
        if let Err(reason) =
            validate_freshness(observed_at_ms, freshness.as_of_ms, freshness.maximum_age_ms)
        {
            return AbsenceDecision::Unknown(reason);
        }
    }
    AbsenceDecision::Permit
}

#[must_use]
pub fn classify_absence(query: AbsenceQuery<'_, '_, '_>) -> AbsenceDecision {
    let AbsenceQuery {
        eligibility,
        resource,
        observation,
        expected_scope,
        scopes,
        evidence: absence,
        freshness,
    } = query;
    if absence.is_some_and(|evidence| evidence.field_sources.len() > MAX_FIELD_SOURCES) {
        return AbsenceDecision::Unknown(AbsenceReason::TooManyFieldSources);
    }
    if eligibility != ResourceEligibility::Eligible {
        return AbsenceDecision::Unknown(AbsenceReason::IneligibleSubject);
    }
    let Some(present_absence) = absence else {
        return AbsenceDecision::Unknown(AbsenceReason::MissingDeployment);
    };
    if present_absence.resource != resource {
        return AbsenceDecision::Unknown(AbsenceReason::SubjectMismatch);
    }
    let Some(deployment) = present_absence.deployment else {
        return AbsenceDecision::Unknown(AbsenceReason::MissingDeployment);
    };
    let evidence = ValidationEvidence {
        resource,
        observation,
        expected_scope,
        scopes,
        absence: present_absence,
        deployment,
        freshness,
    };
    match validate_absence(&evidence) {
        Ok(()) if observation.tags().is_empty() => AbsenceDecision::Permit,
        Ok(()) => AbsenceDecision::Unknown(AbsenceReason::ObservationMismatch),
        Err(reason) => AbsenceDecision::Unknown(reason),
    }
}

fn validate_absence(evidence: &ValidationEvidence<'_, '_, '_>) -> Result<(), AbsenceReason> {
    let ValidationEvidence {
        resource,
        observation,
        expected_scope,
        scopes,
        absence,
        deployment,
        freshness,
    } = evidence;
    deployment_status(deployment, resource)?;
    let Some(source) = exact_field_source(absence.field_sources, resource) else {
        return Err(source_reason(absence.field_sources, resource));
    };
    let scope = absence
        .scope_source
        .ok_or(AbsenceReason::MissingScopeObservation)?;
    let provenance_bound = source.sweep_digest.is_some() && source.scope_digest.is_some();
    let sweep_matches = source
        .sweep_digest
        .as_ref()
        .is_some_and(|source_digest| scope.matches_sweep(source_digest));
    if !decision::same_sweep_is_bound(sweep_matches, provenance_bound) {
        return Err(if provenance_bound {
            AbsenceReason::SweepMismatch
        } else {
            AbsenceReason::UnboundObservation
        });
    }
    let (source_matches, field_complete) =
        validate_source(source, resource, observation, expected_scope)?;
    let scope_complete = validate_scope_authority(
        scopes,
        expected_scope,
        absence.scope_source,
        freshness.as_of_ms,
        freshness.maximum_age_ms,
    )?;
    let fresh = match validate_freshness(
        source.observed_at_ms,
        freshness.as_of_ms,
        freshness.maximum_age_ms,
    ) {
        Ok(()) => true,
        Err(reason) => return Err(reason),
    };
    let permitted = decision::absence_is_permitted(AbsenceGate {
        eligible: true,
        deployed: deployment.disposition == EstateDisposition::Deployed,
        identity_matches: deployment_matches(deployment, resource),
        source_matches,
        scope_complete,
        field_complete,
        fresh,
        empty: observation.tags().is_empty(),
        sweep_matches,
        bound: provenance_bound,
    });
    if permitted {
        Ok(())
    } else {
        Err(AbsenceReason::ObservationMismatch)
    }
}

fn deployment_status(
    deployment: &EstateRecord,
    resource: &ResourceKey,
) -> Result<(), AbsenceReason> {
    match deployment.disposition {
        EstateDisposition::Excluded => return Err(AbsenceReason::ExcludedSubject),
        EstateDisposition::Unknown | EstateDisposition::Unreadable => {
            return Err(AbsenceReason::UnknownDeployment);
        }
        EstateDisposition::Deployed => {}
    }
    if deployment_matches(deployment, resource) {
        Ok(())
    } else {
        Err(AbsenceReason::DeploymentMismatch)
    }
}

fn deployment_matches(deployment: &EstateRecord, resource: &ResourceKey) -> bool {
    deployment.account == resource.account.as_str()
        && deployment.region == resource.region.as_str()
        && deployment.kind == resource.kind.as_str()
        && deployment.id == resource.id.as_str()
}

fn exact_field_source<'a>(
    sources: &'a [SubjectFieldSource<'a>],
    resource: &ResourceKey,
) -> Option<&'a SubjectFieldSource<'a>> {
    let [source] = sources else {
        return None;
    };
    (source.resource == resource && source.field == FieldIdentity::Tags).then_some(source)
}

fn source_reason(sources: &[SubjectFieldSource<'_>], resource: &ResourceKey) -> AbsenceReason {
    if sources.is_empty() {
        return AbsenceReason::MissingFieldSource;
    }
    let matching = sources
        .iter()
        .filter(|source| source.resource == resource)
        .count();
    if matching > 1 {
        return AbsenceReason::ConflictingFieldSources;
    }
    if matching == 0 {
        return AbsenceReason::UnrelatedFieldSource;
    }
    if sources.len() > 1 {
        return AbsenceReason::UnrelatedFieldSource;
    }
    let Some(source) = sources.first() else {
        return AbsenceReason::MissingFieldSource;
    };
    if source.resource != resource {
        AbsenceReason::UnrelatedFieldSource
    } else if source.field != FieldIdentity::Tags {
        AbsenceReason::FieldMismatch
    } else {
        AbsenceReason::MissingFieldSource
    }
}

fn validate_source(
    source: &SubjectFieldSource<'_>,
    resource: &ResourceKey,
    observation: &TagObservation,
    expected_scope: &ScopeKey,
) -> Result<(bool, bool), AbsenceReason> {
    if source.observation != observation || observation.resource() != resource {
        return Err(AbsenceReason::ObservationMismatch);
    }
    let expected_scope_bytes =
        inventory_core::inventory::page_charge::encode_scope_key(expected_scope)
            .map_err(|_| AbsenceReason::ScopeMismatch)?;
    let expected_scope_digest = *blake3::hash(&expected_scope_bytes).as_bytes();
    if source.scope_digest != Some(expected_scope_digest) {
        return Err(AbsenceReason::ScopeMismatch);
    }
    if source.scope != expected_scope
        || expected_scope.account() != &resource.account
        || expected_scope.region() != &resource.region
    {
        return Err(AbsenceReason::ScopeMismatch);
    }
    match (source.coverage, observation.coverage()) {
        (FieldCoverage::Complete, TagCoverage::Complete) => Ok((true, true)),
        (FieldCoverage::Complete, TagCoverage::Partial) | (FieldCoverage::Partial, _) => {
            Err(AbsenceReason::PartialField)
        }
        (FieldCoverage::Complete, TagCoverage::Failed) | (FieldCoverage::Failed, _) => {
            Err(AbsenceReason::FailedField)
        }
        (FieldCoverage::Complete, TagCoverage::Unobserved) | (FieldCoverage::Unobserved, _) => {
            Err(AbsenceReason::UnobservedField)
        }
    }
}

fn validate_scope_outcome(
    scopes: &[&ScopeEvidence<'_>],
    expected_scope: &ScopeKey,
) -> Result<(), AbsenceReason> {
    let mut matching = scopes.iter().filter(|entry| entry.scope == expected_scope);
    let Some(first) = matching.next() else {
        return Err(AbsenceReason::MissingScope);
    };
    if matching.any(|entry| entry.outcome != first.outcome) {
        return Err(AbsenceReason::ConflictingScope);
    }
    match first.outcome {
        ScopeOutcome::Complete => Ok(()),
        outcome @ (ScopeOutcome::Partial
        | ScopeOutcome::Inaccessible
        | ScopeOutcome::Unsupported
        | ScopeOutcome::Failed
        | ScopeOutcome::Unobserved) => Err(AbsenceReason::IncompleteScope(outcome)),
    }
}

fn validate_scope_authority(
    scopes: &[&ScopeEvidence<'_>],
    expected_scope: &ScopeKey,
    source: Option<&ScopeCoverageSource<'_>>,
    as_of_ms: i64,
    maximum_age_ms: i64,
) -> Result<bool, AbsenceReason> {
    validate_scope_outcome(scopes, expected_scope)?;
    let Some(present_source) = source else {
        return Err(AbsenceReason::MissingScopeObservation);
    };
    if present_source.scope != expected_scope {
        return Err(AbsenceReason::ScopeMismatch);
    }
    if present_source.outcome != ScopeOutcome::Complete {
        return Err(AbsenceReason::IncompleteScope(present_source.outcome));
    }
    let Some(last_complete_at_ms) = present_source.last_complete_at_ms else {
        return Err(AbsenceReason::MissingScopeObservation);
    };
    validate_freshness(present_source.observed_at_ms, as_of_ms, maximum_age_ms)?;
    validate_freshness(last_complete_at_ms, as_of_ms, maximum_age_ms)?;
    Ok(true)
}

fn validate_freshness(
    observed_at_ms: i64,
    as_of_ms: i64,
    maximum_age_ms: i64,
) -> Result<(), AbsenceReason> {
    if observed_at_ms < 0 || as_of_ms < 0 || maximum_age_ms < 0 {
        return Err(AbsenceReason::InvalidTime);
    }
    let Some(age_ms) = as_of_ms.checked_sub(observed_at_ms) else {
        return Err(AbsenceReason::InvalidTime);
    };
    if age_ms < 0 || age_ms > maximum_age_ms {
        Err(AbsenceReason::StaleField)
    } else {
        Ok(())
    }
}
