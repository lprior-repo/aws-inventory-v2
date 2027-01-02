use super::h01::{
    Change, Comparability, Completeness, HistoryComparison, IdentityMismatch,
    MAX_FIELDS_PER_SNAPSHOT, MAX_HISTORY_OBSERVATIONS, MAX_SCOPES_PER_SNAPSHOT, Snapshot,
    compare_snapshots,
};
use inventory_core::{
    catalog::runtime::{Emission, RuntimeCatalog},
    inventory::{
        EpochMillis, Observation, ResourceKey, ScopeKey, Tag, TagCoverage, TagObservation,
    },
    record::{FieldId, Key, Record, RecordError, Value, selected_content_hash},
};
use std::collections::{BTreeMap, BTreeSet};

mod decision;

const MAX_COVERED_FIELD_COMPARISONS: usize = 262_144;
const MAX_COVERED_FIELD_IDS: usize = MAX_FIELDS_PER_SNAPSHOT * MAX_SCOPES_PER_SNAPSHOT * 2;
const MAX_COVERED_FIELD_RESULTS: usize = 1_048_576;
const MAX_COVERED_TAG_RESULTS: usize = 1_048_576;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoveredFieldChange {
    Added {
        subject: ResourceKey,
        field: FieldId,
        current: Value,
    },
    Removed {
        subject: ResourceKey,
        field: FieldId,
        prior: Value,
    },
    Changed {
        subject: ResourceKey,
        field: FieldId,
        prior: Value,
        current: Value,
    },
    Unknown {
        subject: ResourceKey,
        field: FieldId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldComparison {
    pub history: HistoryComparison,
    pub fields: Vec<CoveredFieldChange>,
}
#[derive(Clone, Copy)]
pub struct ConfigurationSnapshot<'snapshot, 'observations, 'catalog> {
    pub snapshot: &'snapshot Snapshot<'observations>,
    pub captured_at: EpochMillis,
    pub tags: &'snapshot [TagObservation],
    pub catalog: &'snapshot RuntimeCatalog<'catalog>,
}

impl std::fmt::Debug for ConfigurationSnapshot<'_, '_, '_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ConfigurationSnapshot")
            .field("snapshot", &self.snapshot)
            .field("captured_at", &self.captured_at)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagChange {
    pub resource: ResourceKey,
    pub change: Change<Tag>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TagComparison {
    Comparable(Vec<TagChange>),
    Unknown,
    Incompatible(IdentityMismatch),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigurationComparison {
    pub history: HistoryComparison,
    pub fields: Vec<CoveredFieldChange>,
    pub tags: TagComparison,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConfigurationComparisonError {
    #[error("configuration field comparison failed")]
    Fields(#[from] FieldComparisonError),
    #[error("configuration comparison is incompatible: {0:?}")]
    Incompatible(IdentityMismatch),
    #[error("configuration comparison interval runs backwards")]
    CaptureTimeOrder,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FieldComparisonError {
    #[error("covered history field could not be decoded")]
    Record(#[from] RecordError),
}

pub fn compare_configuration_snapshots(
    prior: &ConfigurationSnapshot<'_, '_, '_>,
    current: &ConfigurationSnapshot<'_, '_, '_>,
    required_fields: &BTreeSet<FieldId>,
) -> Result<ConfigurationComparison, ConfigurationComparisonError> {
    if current.captured_at < prior.captured_at {
        return Err(ConfigurationComparisonError::CaptureTimeOrder);
    }
    if prior.tags.len() > MAX_HISTORY_OBSERVATIONS || current.tags.len() > MAX_HISTORY_OBSERVATIONS
    {
        return Err(ConfigurationComparisonError::Incompatible(
            IdentityMismatch::Limit,
        ));
    }
    let tag_result_bound = prior
        .tags
        .iter()
        .chain(current.tags.iter())
        .try_fold(0usize, |count, observation| {
            count.checked_add(observation.tags().len())
        });
    if tag_result_bound.is_none_or(|count| count > MAX_COVERED_TAG_RESULTS) {
        return Err(ConfigurationComparisonError::Incompatible(
            IdentityMismatch::Limit,
        ));
    }
    let comparison = compare_covered_fields(
        prior.snapshot,
        current.snapshot,
        prior.catalog,
        current.catalog,
    )?;
    let comparable = matches!(comparison.history.comparability, Comparability::Comparable);
    let required_complete =
        required_fields_complete(
            required_fields,
            &prior.snapshot.field_completeness,
            &current.snapshot.field_completeness,
        ) && required_fields_observed(required_fields, prior.snapshot.observations)
            .map_err(FieldComparisonError::from)?
            && required_fields_observed(required_fields, current.snapshot.observations)
                .map_err(FieldComparisonError::from)?;
    if comparable && !decision::comparison_publication_admitted(comparable, required_complete) {
        return Ok(ConfigurationComparison {
            history: incompatible_fields(
                comparison.history,
                IdentityMismatch::SnapshotCompleteness,
            )?
            .history,
            fields: Vec::new(),
            tags: TagComparison::Incompatible(IdentityMismatch::SnapshotCompleteness),
        });
    }
    let tags = compare_configuration_tags(&comparison.history.comparability, prior, current);
    let mut history = comparison.history;
    history.fields = semantic_field_changes(
        &comparison.fields,
        &observation_index(prior.snapshot.observations),
        &observation_index(current.snapshot.observations),
    )?;
    Ok(ConfigurationComparison {
        history,
        fields: comparison.fields,
        tags,
    })
}

fn compare_configuration_tags(
    comparability: &Comparability,
    prior: &ConfigurationSnapshot<'_, '_, '_>,
    current: &ConfigurationSnapshot<'_, '_, '_>,
) -> TagComparison {
    let reason = match comparability {
        Comparability::Comparable => None,
        Comparability::Incompatible(reason) => Some(reason.clone()),
    };
    if let Some(present_reason) = reason {
        return TagComparison::Incompatible(present_reason);
    }
    if prior.tags.is_empty()
        || current.tags.is_empty()
        || prior
            .tags
            .iter()
            .chain(current.tags.iter())
            .any(|observation| !tag_complete(observation.coverage()))
    {
        return TagComparison::Unknown;
    }
    match compare_tags(
        prior.tags,
        current.tags,
        &prior.snapshot.selected_scopes,
        prior.catalog,
    ) {
        Ok(changes) => TagComparison::Comparable(changes),
        Err(failed_reason) => TagComparison::Incompatible(failed_reason),
    }
}

fn compare_tags(
    prior: &[TagObservation],
    current: &[TagObservation],
    scopes: &BTreeSet<ScopeKey>,
    catalog: &RuntimeCatalog<'_>,
) -> Result<Vec<TagChange>, IdentityMismatch> {
    if prior.len() > MAX_HISTORY_OBSERVATIONS || current.len() > MAX_HISTORY_OBSERVATIONS {
        return Err(IdentityMismatch::Limit);
    }
    let tag_result_bound = prior
        .iter()
        .chain(current.iter())
        .try_fold(0usize, |count, observation| {
            count.checked_add(observation.tags().len())
        });
    if tag_result_bound.is_none_or(|count| count > MAX_COVERED_TAG_RESULTS) {
        return Err(IdentityMismatch::Limit);
    }
    if !tag_observations_in_scope(prior, scopes, catalog)
        || !tag_observations_in_scope(current, scopes, catalog)
    {
        return Err(IdentityMismatch::ScopeSelection);
    }
    if has_duplicate_tag_resource(prior) || has_duplicate_tag_resource(current) {
        return Err(IdentityMismatch::DuplicateStableId);
    }
    let prior_by_resource: BTreeMap<&ResourceKey, &TagObservation> = prior
        .iter()
        .map(|observation| (observation.resource(), observation))
        .collect();
    let current_by_resource: BTreeMap<&ResourceKey, &TagObservation> = current
        .iter()
        .map(|observation| (observation.resource(), observation))
        .collect();
    let resources: BTreeSet<&ResourceKey> = prior_by_resource
        .keys()
        .chain(current_by_resource.keys())
        .copied()
        .collect();
    resources
        .into_iter()
        .try_fold(Vec::new(), |mut changes, resource| {
            match (
                prior_by_resource.get(resource),
                current_by_resource.get(resource),
            ) {
                (Some(before), Some(after)) => {
                    changes.extend(compare_tag_pair(resource, before, after))
                }
                (Some(before), None) if tag_observed(before.coverage()) => {
                    changes.extend(before.tags().iter().cloned().map(|tag| TagChange {
                        resource: resource.clone(),
                        change: Change::UncertainRemoval(tag),
                    }));
                }
                _ => {}
            }
            Ok(changes)
        })
}

fn compare_tag_pair(
    resource: &ResourceKey,
    prior: &TagObservation,
    current: &TagObservation,
) -> Vec<TagChange> {
    if !tag_observed(prior.coverage()) {
        return Vec::new();
    }
    if !tag_observed(current.coverage()) {
        return prior
            .tags()
            .iter()
            .cloned()
            .map(|tag| TagChange {
                resource: resource.clone(),
                change: Change::UncertainRemoval(tag),
            })
            .collect();
    }
    let before: BTreeMap<&str, &Tag> = prior.tags().iter().map(|tag| (tag.key(), tag)).collect();
    let after: BTreeMap<&str, &Tag> = current.tags().iter().map(|tag| (tag.key(), tag)).collect();
    let keys: BTreeSet<&str> = before.keys().chain(after.keys()).copied().collect();
    keys.into_iter()
        .filter_map(|key| {
            let before_tag = before.get(key).copied();
            let after_tag = after.get(key).copied();
            let change = match (before_tag, after_tag) {
                (Some(present_before_tag), Some(present_after_tag))
                    if present_before_tag.value() != present_after_tag.value() =>
                {
                    Some(Change::Changed(
                        present_before_tag.clone(),
                        present_after_tag.clone(),
                    ))
                }
                (Some(present_before_tag), None) if tag_complete(current.coverage()) => {
                    Some(Change::Removed(present_before_tag.clone()))
                }
                (Some(present_before_tag), None) => {
                    Some(Change::UncertainRemoval(present_before_tag.clone()))
                }
                (None, Some(present_after_tag))
                    if tag_complete(prior.coverage()) && tag_observed(current.coverage()) =>
                {
                    Some(Change::Added(present_after_tag.clone()))
                }
                _ => None,
            }?;
            Some(TagChange {
                resource: resource.clone(),
                change,
            })
        })
        .collect()
}

fn tag_observations_in_scope(
    observations: &[TagObservation],
    scopes: &BTreeSet<ScopeKey>,
    catalog: &RuntimeCatalog<'_>,
) -> bool {
    observations.iter().all(|observation| {
        scopes.iter().any(|scope| {
            scope.account() == &observation.resource().account
                && scope.region() == &observation.resource().region
                && resource_matches_scope(observation.resource(), scope, catalog)
        })
    })
}

fn has_duplicate_tag_resource(observations: &[TagObservation]) -> bool {
    let mut resources = BTreeSet::new();
    observations
        .iter()
        .any(|observation| !resources.insert(observation.resource()))
}

fn tag_complete(coverage: TagCoverage) -> bool {
    matches!(coverage, TagCoverage::Complete)
}

fn tag_observed(coverage: TagCoverage) -> bool {
    matches!(coverage, TagCoverage::Complete | TagCoverage::Partial)
}

pub fn compare_covered_fields(
    prior: &Snapshot<'_>,
    current: &Snapshot<'_>,
    prior_catalog: &RuntimeCatalog<'_>,
    current_catalog: &RuntimeCatalog<'_>,
) -> Result<FieldComparison, FieldComparisonError> {
    let mut history = compare_snapshots(prior, current, prior_catalog, current_catalog);
    if !matches!(history.comparability, Comparability::Comparable) {
        return Ok(FieldComparison {
            history,
            fields: Vec::new(),
        });
    }
    if prior.observations.len() > MAX_HISTORY_OBSERVATIONS
        || current.observations.len() > MAX_HISTORY_OBSERVATIONS
    {
        return incompatible_fields(history, IdentityMismatch::Limit);
    }
    let before = observation_index(prior.observations);
    let after = observation_index(current.observations);
    let candidates = candidate_field_index(prior, current);
    let field_count = candidates
        .values()
        .try_fold(0usize, |total, fields| total.checked_add(fields.len()));
    let work = field_count.and_then(|count| {
        count.checked_mul(prior.observations.len().max(current.observations.len()))
    });
    let results = field_count.and_then(|count| count.checked_mul(before.len()));
    if field_count.is_none_or(|count| count > MAX_COVERED_FIELD_IDS)
        || work.is_none_or(|count| count > MAX_COVERED_FIELD_COMPARISONS)
        || results.is_none_or(|count| count > MAX_COVERED_FIELD_RESULTS)
    {
        return incompatible_fields(history, IdentityMismatch::Limit);
    }
    let fields = before
        .iter()
        .try_fold(Vec::new(), |mut changes, (subject, old)| {
            if let Some(new) = after.get(subject).copied() {
                let scopes = matching_scopes(subject, &prior.selected_scopes, prior_catalog);
                changes.extend(compare_subject_fields(
                    subject,
                    (old, new),
                    &scopes,
                    &candidates,
                    &history.scope_fields_compared,
                )?);
            }
            Ok::<Vec<CoveredFieldChange>, RecordError>(changes)
        })?;
    history.fields = semantic_field_changes(&fields, &before, &after)?;
    Ok(FieldComparison { history, fields })
}

fn incompatible_fields(
    mut history: HistoryComparison,
    reason: IdentityMismatch,
) -> Result<FieldComparison, FieldComparisonError> {
    history.comparability = Comparability::Incompatible(reason);
    history.resources.clear();
    history.fields.clear();
    history.edges.clear();
    history.fields_compared.clear();
    history.scope_fields_compared.clear();
    Ok(FieldComparison {
        history,
        fields: Vec::new(),
    })
}

fn required_fields_complete(
    required_fields: &BTreeSet<FieldId>,
    prior: &BTreeMap<FieldId, Completeness>,
    current: &BTreeMap<FieldId, Completeness>,
) -> bool {
    required_fields.iter().all(|field| {
        let (Some((prior_id, prior_coverage)), Some((current_id, current_coverage))) =
            (prior.get_key_value(field), current.get_key_value(field))
        else {
            return false;
        };
        decision::required_field_admitted(
            prior_id.value(),
            current_id.value(),
            matches!(prior_coverage, Completeness::Complete),
            matches!(current_coverage, Completeness::Complete),
        )
    })
}

fn required_fields_observed(
    required_fields: &BTreeSet<FieldId>,
    observations: &[Observation],
) -> Result<bool, RecordError> {
    observations.iter().try_fold(true, |complete, observation| {
        required_fields
            .iter()
            .try_fold(complete, |item_complete, field| {
                let present = observation.record().root().get_field(*field)?.is_some();
                Ok(item_complete && present)
            })
    })
}

fn compare_subject_fields(
    subject: &ResourceKey,
    (prior, current): (&Observation, &Observation),
    scopes: &[&ScopeKey],
    candidates: &BTreeMap<ScopeKey, BTreeSet<FieldId>>,
    comparable: &BTreeMap<ScopeKey, BTreeSet<FieldId>>,
) -> Result<Vec<CoveredFieldChange>, RecordError> {
    let fields = scopes
        .iter()
        .filter_map(|scope| candidates.get(*scope))
        .flat_map(|fields| fields.iter().copied())
        .collect::<BTreeSet<_>>();
    fields
        .into_iter()
        .try_fold(Vec::new(), |mut changes, field| {
            if let Some(change) =
                compare_field(subject, (prior, current), scopes, comparable, field)?
            {
                changes.push(change);
            }
            Ok(changes)
        })
}

fn compare_field(
    subject: &ResourceKey,
    (prior, current): (&Observation, &Observation),
    scopes: &[&ScopeKey],
    comparable: &BTreeMap<ScopeKey, BTreeSet<FieldId>>,
    field: FieldId,
) -> Result<Option<CoveredFieldChange>, RecordError> {
    let prior_full = field_is_fully_excluded(prior, field);
    let current_full = field_is_fully_excluded(current, field);
    if prior_full && current_full {
        return Ok(None);
    }
    let covered = !scopes.is_empty()
        && scopes.iter().all(|scope| {
            comparable
                .get(*scope)
                .is_some_and(|fields| fields.contains(&field))
        })
        && field_exclusions_match(prior, current, field);
    let before = prior.record().root().get_field(field)?;
    let after = current.record().root().get_field(field)?;
    let changed = match (before, after) {
        (Some(present_before), Some(present_after)) => {
            field_content_hash(prior, field, &present_before)?
                != field_content_hash(current, field, &present_after)?
        }
        (Some(_), None) | (None, Some(_)) | (None, None) => false,
    };
    let unavailable_evidence = !covered && (before.is_some() || after.is_some());
    if unavailable_evidence {
        return Ok(Some(CoveredFieldChange::Unknown {
            subject: subject.clone(),
            field,
        }));
    }
    let decision = decision::field_decision(covered, before.is_some(), after.is_some(), changed);
    match decision {
        decision::FieldDecision::NoChange => Ok(None),
        decision::FieldDecision::Unknown => Ok(Some(CoveredFieldChange::Unknown {
            subject: subject.clone(),
            field,
        })),
        decision::FieldDecision::Added => added_field(subject, field, after),
        decision::FieldDecision::Removed => removed_field(subject, field, before),
        decision::FieldDecision::Changed => changed_field(subject, field, before, after),
    }
}

fn added_field(
    subject: &ResourceKey,
    field: FieldId,
    after: Option<inventory_core::record::ValueRef<'_>>,
) -> Result<Option<CoveredFieldChange>, RecordError> {
    match after {
        Some(value) => Ok(Some(CoveredFieldChange::Added {
            subject: subject.clone(),
            field,
            current: value.to_value()?,
        })),
        None => Ok(None),
    }
}

fn removed_field(
    subject: &ResourceKey,
    field: FieldId,
    before: Option<inventory_core::record::ValueRef<'_>>,
) -> Result<Option<CoveredFieldChange>, RecordError> {
    match before {
        Some(value) => Ok(Some(CoveredFieldChange::Removed {
            subject: subject.clone(),
            field,
            prior: value.to_value()?,
        })),
        None => Ok(None),
    }
}

fn changed_field(
    subject: &ResourceKey,
    field: FieldId,
    before: Option<inventory_core::record::ValueRef<'_>>,
    after: Option<inventory_core::record::ValueRef<'_>>,
) -> Result<Option<CoveredFieldChange>, RecordError> {
    match (before, after) {
        (Some(present_before), Some(present_after)) => Ok(Some(CoveredFieldChange::Changed {
            subject: subject.clone(),
            field,
            prior: present_before.to_value()?,
            current: present_after.to_value()?,
        })),
        (Some(_), None) | (None, Some(_)) | (None, None) => Ok(None),
    }
}

fn candidate_field_index(
    prior: &Snapshot<'_>,
    current: &Snapshot<'_>,
) -> BTreeMap<ScopeKey, BTreeSet<FieldId>> {
    prior
        .selected_scopes
        .iter()
        .map(|scope| {
            let fields = prior
                .scope_field_completeness
                .get(scope)
                .into_iter()
                .flat_map(|fields| fields.keys())
                .chain(
                    current
                        .scope_field_completeness
                        .get(scope)
                        .into_iter()
                        .flat_map(|fields| fields.keys()),
                )
                .copied()
                .collect();
            (scope.clone(), fields)
        })
        .collect()
}

fn field_exclusions_match(prior: &Observation, current: &Observation, field: FieldId) -> bool {
    let before = prior.hash_exclusions();
    let after = current.hash_exclusions();
    before
        .paths()
        .iter()
        .filter(|path| path.first() == Some(&field))
        .eq(after
            .paths()
            .iter()
            .filter(|path| path.first() == Some(&field)))
        && before
            .map_keys()
            .iter()
            .filter(|entry| entry.path().first() == Some(&field))
            .eq(after
                .map_keys()
                .iter()
                .filter(|entry| entry.path().first() == Some(&field)))
}

fn field_content_hash(
    observation: &Observation,
    field: FieldId,
    value: &inventory_core::record::ValueRef<'_>,
) -> Result<[u8; 32], RecordError> {
    let has_nested_exclusions = observation
        .hash_exclusions()
        .paths()
        .iter()
        .any(|path| path.first() == Some(&field) && path.len() > 1)
        || observation
            .hash_exclusions()
            .map_keys()
            .iter()
            .any(|entry| entry.path().first() == Some(&field));
    if !has_nested_exclusions {
        return Ok(*selected_content_hash(*value)?.as_bytes());
    }
    let record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(field),
        value.to_value()?,
    )])))?;
    Ok(*record
        .content_hash(observation.hash_exclusions())?
        .as_bytes())
}

fn semantic_field_changes(
    changes: &[CoveredFieldChange],
    prior: &BTreeMap<&ResourceKey, &Observation>,
    current: &BTreeMap<&ResourceKey, &Observation>,
) -> Result<Vec<super::h01::FieldChange>, FieldComparisonError> {
    changes.iter().try_fold(Vec::new(), |mut output, change| {
        let (subject, field, has_prior, has_current) = match change {
            CoveredFieldChange::Added { subject, field, .. } => (subject, *field, false, true),
            CoveredFieldChange::Removed { subject, field, .. } => (subject, *field, true, false),
            CoveredFieldChange::Changed { subject, field, .. } => (subject, *field, true, true),
            CoveredFieldChange::Unknown { .. } => return Ok(output),
        };
        let before = has_prior
            .then(|| semantic_observation(prior, subject, field))
            .transpose()?
            .flatten();
        let after = has_current
            .then(|| semantic_observation(current, subject, field))
            .transpose()?
            .flatten();
        let next_change = match (before, after) {
            (Some(present_before), Some(present_after)) => {
                Change::Changed(present_before, present_after)
            }
            (Some(present_before), None) => Change::Removed(present_before),
            (None, Some(present_after)) => Change::Added(present_after),
            (None, None) => return Ok(output),
        };
        output.push(super::h01::FieldChange {
            resource: subject.clone(),
            field,
            change: next_change,
        });
        Ok(output)
    })
}

fn semantic_observation(
    observations: &BTreeMap<&ResourceKey, &Observation>,
    subject: &ResourceKey,
    field: FieldId,
) -> Result<Option<super::h01::SemanticValue>, FieldComparisonError> {
    let Some(observation) = observations.get(subject).copied() else {
        return Ok(None);
    };
    let Some(value) = observation.record().root().get_field(field)? else {
        return Ok(None);
    };
    Ok(Some(super::h01::SemanticValue {
        kind: value.kind(),
        fingerprint: field_content_hash(observation, field, &value)?,
    }))
}

fn field_is_fully_excluded(observation: &Observation, field: FieldId) -> bool {
    observation
        .hash_exclusions()
        .paths()
        .iter()
        .any(|path| path.as_ref() == [field])
}

fn observation_index(observations: &[Observation]) -> BTreeMap<&ResourceKey, &Observation> {
    observations
        .iter()
        .map(|observation| (observation.key(), observation))
        .collect()
}

fn matching_scopes<'a>(
    subject: &ResourceKey,
    scopes: &'a BTreeSet<ScopeKey>,
    catalog: &RuntimeCatalog<'_>,
) -> Vec<&'a ScopeKey> {
    scopes
        .iter()
        .filter(|scope| resource_matches_scope(subject, scope, catalog))
        .collect()
}

fn resource_matches_scope(
    subject: &ResourceKey,
    scope: &ScopeKey,
    catalog: &RuntimeCatalog<'_>,
) -> bool {
    if scope.account() != &subject.account || scope.region() != &subject.region {
        return false;
    }
    let Some(plan) = catalog.lookup(scope.service().as_str(), scope.operation().as_str()) else {
        return false;
    };
    let branch = match scope.branch() {
        Some(discriminator) => {
            let Some(branch) = plan
                .branches()
                .iter()
                .find(|branch| branch.discriminator == discriminator)
            else {
                return false;
            };
            Some(branch)
        }
        None if plan.branches().is_empty() => None,
        None => return false,
    };
    plan.effective_emission(branch) == Emission::EmitMetadata
        && plan
            .resource_emissions()
            .iter()
            .any(|emission| emission.emits_kind(&subject.kind))
}
