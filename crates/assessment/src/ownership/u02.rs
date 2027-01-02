use inventory_core::inventory::{
    MAX_RESOURCE_TAGS, MAX_TAG_KEY_CHARS, MAX_TAG_VALUE_CHARS, ResourceKey, Tag, TagCoverage,
    TagObservation, TagSource,
};
use sha2::{Digest, Sha256};
use thiserror::Error;

use super::u01::{OwnershipPolicy, OwnershipStrategy, StrategyPriority};

mod decision;

pub const MAX_OWNER_ID_CHARS: usize = 256;
const MAX_OWNER_ID_BYTES: usize = MAX_OWNER_ID_CHARS * 4;
pub const MAX_SOURCE_REF_CHARS: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OwnerId(String);

impl OwnerId {
    pub fn parse(value: &str) -> Result<Self, DirectError> {
        validate_owner_id(value)?;
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceRef(String);

impl SourceRef {
    pub fn parse(value: &str) -> Result<Self, DirectError> {
        if value.len() > MAX_SOURCE_REF_CHARS {
            return Err(DirectError::InvalidSourceRef);
        }
        let (chars, bytes, has_control) = source_ref_shape(value);
        if !decision::source_ref_admitted(chars, bytes, MAX_SOURCE_REF_CHARS, has_control) {
            return Err(DirectError::InvalidSourceRef);
        }
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TagKey(String);

impl TagKey {
    pub fn parse(value: &str) -> Result<Self, DirectError> {
        if value.is_empty()
            || value.chars().count() > MAX_TAG_KEY_CHARS
            || value.chars().any(char::is_control)
        {
            return Err(DirectError::InvalidTag);
        }
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectOverride {
    pub owner: OwnerId,
    pub source_ref: SourceRef,
    pub priority: StrategyPriority,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagObservationRef<'a> {
    pub resource: &'a ResourceKey,
    pub coverage: TagCoverage,
    pub source: TagSource,
    pub tags: &'a [Tag],
}

impl<'a> From<&'a TagObservation> for TagObservationRef<'a> {
    fn from(observation: &'a TagObservation) -> Self {
        Self {
            resource: observation.resource(),
            coverage: observation.coverage(),
            source: observation.source(),
            tags: observation.tags(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectOwnerQuery<'a> {
    pub resource: &'a ResourceKey,
    pub configured_owner_tag_keys: Box<[TagKey]>,
    pub explicit_override: Option<DirectOverride>,
    pub tag_observation: Option<TagObservationRef<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Confidence(u8);

impl Confidence {
    pub fn new(value: u8) -> Result<Self, DirectError> {
        if value > 100 {
            return Err(DirectError::InvalidConfidence);
        }
        Ok(Self(value))
    }

    #[must_use]
    pub const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagCandidateProvenance {
    pub tag_key: String,
    pub tag_value: String,
    pub original_case_key: String,
    pub original_case_value: String,
    pub source: TagSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateProvenance {
    pub source_ref: SourceRef,
    pub tag: Option<TagCandidateProvenance>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactCode {
    ExplicitOverrideSelected,
    TagOwnerSelected,
    LowerCandidateVisible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceCoverage {
    Tag(TagCoverage),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupportingFact {
    pub source_ref: SourceRef,
    pub description: FactCode,
    pub observed: bool,
    pub coverage: EvidenceCoverage,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectCandidate {
    pub owner: OwnerId,
    pub strategy: OwnershipStrategy,
    pub priority: StrategyPriority,
    pub confidence: Confidence,
    pub facts: Box<[SupportingFact]>,
    pub provenance: CandidateProvenance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    TagReadFailed,
    TagReadPartial,
    TagReadUnobserved,
    MissingResourceObservation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictReason {
    EqualPriorityConflict,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub selected_owner: OwnerId,
    pub selected_priority: StrategyPriority,
    pub lower_candidates: Box<[DirectCandidate]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DirectEvidenceOutcome {
    DirectCandidates {
        selected: Option<DirectCandidate>,
        candidates: Box<[DirectCandidate]>,
        conflicts: Box<[Conflict]>,
        coverage: TagCoverage,
        source: Option<TagSource>,
    },
    Conflicting {
        candidates: Box<[DirectCandidate]>,
        coverage: TagCoverage,
        source: Option<TagSource>,
        reason: ConflictReason,
    },
    Unknown {
        reason: UnknownReason,
        coverage: TagCoverage,
        source: Option<TagSource>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnerResolution {
    Owner {
        selected: DirectCandidate,
        conflicts: Box<[Conflict]>,
        coverage: TagCoverage,
        source: Option<TagSource>,
    },
    Unowned {
        coverage: TagCoverage,
        source: Option<TagSource>,
    },
    Unknown {
        reason: UnknownReason,
        coverage: TagCoverage,
        source: Option<TagSource>,
    },
    Conflicting {
        candidates: Box<[DirectCandidate]>,
        coverage: TagCoverage,
        source: Option<TagSource>,
        reason: ConflictReason,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum DirectError {
    #[error("duplicate configured owner tag key")]
    DuplicateTagKey,
    #[error("tag observation exceeds {MAX_RESOURCE_TAGS} tags")]
    TooManyTags,
    #[error("tag observation contains invalid tag data")]
    InvalidTag,
    #[error("invalid owner identifier")]
    InvalidOwnerId,
    #[error("invalid source reference")]
    InvalidSourceRef,
    #[error("invalid direct ownership override")]
    InvalidOverride,
    #[error("confidence must be between zero and one hundred")]
    InvalidConfidence,
}

pub fn gather_direct_candidates(
    query: &DirectOwnerQuery<'_>,
    policy: &OwnershipPolicy,
) -> Result<DirectEvidenceOutcome, DirectError> {
    validate_query(query)?;
    let coverage = query
        .tag_observation
        .as_ref()
        .map_or(TagCoverage::Unobserved, |observation| observation.coverage);
    let candidates = override_candidate(query.explicit_override.as_ref(), policy, coverage)?
        .into_iter()
        .collect::<Vec<_>>();
    evaluate_tag_observation(query, policy, candidates, coverage)
}

pub fn resolve_direct_owner(
    query: &DirectOwnerQuery<'_>,
    policy: &OwnershipPolicy,
) -> Result<OwnerResolution, DirectError> {
    let evidence = gather_direct_candidates(query, policy)?;
    consume_direct_evidence(evidence)
}

fn consume_direct_evidence(
    evidence: DirectEvidenceOutcome,
) -> Result<OwnerResolution, DirectError> {
    match evidence {
        DirectEvidenceOutcome::DirectCandidates {
            selected: Some(selected),
            conflicts,
            coverage,
            source,
            ..
        } => Ok(OwnerResolution::Owner {
            selected,
            conflicts,
            coverage,
            source,
        }),
        DirectEvidenceOutcome::DirectCandidates {
            selected: None,
            coverage,
            source,
            ..
        } if super::owner::decision::owner_resolution_code(
            false,
            coverage == TagCoverage::Complete,
            false,
        ) == super::owner::decision::OPERATIONAL_UNOWNED =>
        {
            Ok(OwnerResolution::Unowned { coverage, source })
        }
        DirectEvidenceOutcome::DirectCandidates {
            selected: None,
            coverage,
            source,
            ..
        } => Ok(OwnerResolution::Unknown {
            reason: coverage_reason(coverage),
            coverage,
            source,
        }),
        DirectEvidenceOutcome::Conflicting {
            candidates,
            coverage,
            source,
            reason,
        } => Ok(OwnerResolution::Conflicting {
            candidates,
            coverage,
            source,
            reason,
        }),
        DirectEvidenceOutcome::Unknown {
            reason,
            coverage,
            source,
        } => {
            let resolution = super::owner::decision::owner_resolution_code(
                false,
                coverage == TagCoverage::Complete,
                false,
            );
            if resolution == super::owner::decision::OPERATIONAL_UNOWNED {
                Ok(OwnerResolution::Unowned { coverage, source })
            } else {
                Ok(OwnerResolution::Unknown {
                    reason,
                    coverage,
                    source,
                })
            }
        }
    }
}

fn evaluate_tag_observation(
    query: &DirectOwnerQuery<'_>,
    policy: &OwnershipPolicy,
    mut candidates: Vec<DirectCandidate>,
    coverage: TagCoverage,
) -> Result<DirectEvidenceOutcome, DirectError> {
    let Some(observation) = query.tag_observation.as_ref() else {
        return resolve_without_observation(candidates, coverage);
    };
    if query.resource != observation.resource {
        return resolve_without_matching_resource(candidates, observation);
    }
    if coverage != TagCoverage::Complete {
        return resolve_without_complete_tags(candidates, observation, coverage);
    }
    candidates.extend(collect_tag_candidates(
        query,
        observation,
        policy,
        coverage,
    )?);
    sort_candidates(&mut candidates);
    resolve_candidates(candidates, coverage, Some(observation.source))
}

fn resolve_without_observation(
    candidates: Vec<DirectCandidate>,
    coverage: TagCoverage,
) -> Result<DirectEvidenceOutcome, DirectError> {
    if candidates.is_empty() {
        return Ok(unknown(
            UnknownReason::MissingResourceObservation,
            TagCoverage::Unobserved,
            None,
        ));
    }
    resolve_candidates(candidates, coverage, None)
}

fn resolve_without_matching_resource(
    candidates: Vec<DirectCandidate>,
    observation: &TagObservationRef<'_>,
) -> Result<DirectEvidenceOutcome, DirectError> {
    if candidates.is_empty() {
        return Ok(unknown(
            UnknownReason::MissingResourceObservation,
            TagCoverage::Unobserved,
            Some(observation.source),
        ));
    }
    resolve_candidates(candidates, TagCoverage::Unobserved, None)
}

fn resolve_without_complete_tags(
    candidates: Vec<DirectCandidate>,
    observation: &TagObservationRef<'_>,
    coverage: TagCoverage,
) -> Result<DirectEvidenceOutcome, DirectError> {
    if candidates.is_empty() {
        return Ok(unknown(
            coverage_reason(coverage),
            coverage,
            Some(observation.source),
        ));
    }
    resolve_candidates(candidates, coverage, Some(observation.source))
}

fn validate_query(query: &DirectOwnerQuery<'_>) -> Result<(), DirectError> {
    validate_configured_keys(&query.configured_owner_tag_keys)?;
    if let Some(observation) = query.tag_observation.as_ref() {
        validate_observation(observation)?;
    }
    if let Some(override_value) = query.explicit_override.as_ref() {
        validate_override(override_value)?;
    }
    Ok(())
}

fn validate_configured_keys(keys: &[TagKey]) -> Result<(), DirectError> {
    if keys.len() > MAX_RESOURCE_TAGS {
        return Err(DirectError::TooManyTags);
    }
    for (index, key) in keys.iter().enumerate() {
        if !valid_tag_key(key.as_str()) {
            return Err(DirectError::InvalidTag);
        }
        if keys.iter().take(index).any(|earlier| earlier == key) {
            return Err(DirectError::DuplicateTagKey);
        }
    }
    Ok(())
}

fn validate_observation(observation: &TagObservationRef<'_>) -> Result<(), DirectError> {
    if observation.tags.len() > MAX_RESOURCE_TAGS {
        return Err(DirectError::TooManyTags);
    }
    for (index, tag) in observation.tags.iter().enumerate() {
        if tag.key().chars().count() > MAX_TAG_KEY_CHARS
            || tag.value().chars().count() > MAX_TAG_VALUE_CHARS
            || !valid_tag_key(tag.key())
            || tag.value().contains('\0')
        {
            return Err(DirectError::InvalidTag);
        }
        if observation
            .tags
            .iter()
            .take(index)
            .any(|earlier| earlier.key() == tag.key())
        {
            return Err(DirectError::DuplicateTagKey);
        }
    }
    Ok(())
}

fn validate_override(value: &DirectOverride) -> Result<(), DirectError> {
    if value.priority.rank() != OwnershipStrategy::ExplicitOverride.fixed_rank() {
        return Err(DirectError::InvalidOverride);
    }
    Ok(())
}

fn override_candidate(
    value: Option<&DirectOverride>,
    policy: &OwnershipPolicy,
    coverage: TagCoverage,
) -> Result<Option<DirectCandidate>, DirectError> {
    let Some(present_value) = value else {
        return Ok(None);
    };
    let priority = policy
        .rank_of(OwnershipStrategy::ExplicitOverride)
        .ok_or(DirectError::InvalidOverride)?;
    if present_value.priority != priority {
        return Err(DirectError::InvalidOverride);
    }
    let fact = SupportingFact {
        source_ref: present_value.source_ref.clone(),
        description: FactCode::ExplicitOverrideSelected,
        observed: true,
        coverage: EvidenceCoverage::Tag(coverage),
    };
    Ok(Some(DirectCandidate {
        owner: present_value.owner.clone(),
        strategy: OwnershipStrategy::ExplicitOverride,
        priority,
        confidence: Confidence(100),
        facts: vec![fact].into_boxed_slice(),
        provenance: CandidateProvenance {
            source_ref: present_value.source_ref.clone(),
            tag: None,
        },
    }))
}

fn collect_tag_candidates(
    query: &DirectOwnerQuery<'_>,
    observation: &TagObservationRef<'_>,
    policy: &OwnershipPolicy,
    coverage: TagCoverage,
) -> Result<Vec<DirectCandidate>, DirectError> {
    let Some(priority) = policy.rank_of(OwnershipStrategy::Tags) else {
        return Ok(Vec::new());
    };
    let mut candidates = Vec::new();
    for configured_key in query.configured_owner_tag_keys.iter() {
        if let Some(tag) = observation
            .tags
            .iter()
            .find(|tag| decision::exact_identifier_match(configured_key.as_str(), tag.key()))
        {
            let owner = OwnerId::parse(tag.value())?;
            let source_ref = source_for_tag(query.resource, tag.key(), observation.source)?;
            let provenance = TagCandidateProvenance {
                tag_key: tag.key().to_owned(),
                tag_value: tag.value().to_owned(),
                original_case_key: tag.key().to_owned(),
                original_case_value: tag.value().to_owned(),
                source: observation.source,
            };
            let fact = SupportingFact {
                source_ref: source_ref.clone(),
                description: FactCode::TagOwnerSelected,
                observed: true,
                coverage: EvidenceCoverage::Tag(coverage),
            };
            candidates.push(DirectCandidate {
                owner,
                strategy: OwnershipStrategy::Tags,
                priority,
                confidence: Confidence(90),
                facts: vec![fact].into_boxed_slice(),
                provenance: CandidateProvenance {
                    source_ref,
                    tag: Some(provenance),
                },
            });
        }
    }
    Ok(candidates)
}

fn source_for_tag(
    resource: &ResourceKey,
    key: &str,
    source: TagSource,
) -> Result<SourceRef, DirectError> {
    let source_name = source.as_str();
    let capacity = match source {
        TagSource::Inline => 140,
        TagSource::Dedicated => 143,
    };
    let mut text = String::with_capacity(capacity);
    text.push_str("tag:");
    text.push_str(source_name);
    text.push(':');
    use std::fmt::Write as _;
    for byte in resource.digest().as_bytes() {
        write!(&mut text, "{byte:02x}").map_err(|_| DirectError::InvalidTag)?;
    }
    text.push(':');
    let key_digest = Sha256::digest(key.as_bytes());
    for byte in key_digest {
        write!(&mut text, "{byte:02x}").map_err(|_| DirectError::InvalidTag)?;
    }
    SourceRef::parse(&text)
}

fn sort_candidates(candidates: &mut [DirectCandidate]) {
    candidates.sort_by(|left, right| {
        left.priority
            .cmp(&right.priority)
            .then_with(|| left.owner.cmp(&right.owner))
            .then_with(|| provenance_key(&left.provenance).cmp(provenance_key(&right.provenance)))
    });
}

fn provenance_key(value: &CandidateProvenance) -> &str {
    value.tag.as_ref().map_or(value.source_ref.as_str(), |tag| {
        tag.original_case_key.as_str()
    })
}

fn resolve_candidates(
    candidates: Vec<DirectCandidate>,
    coverage: TagCoverage,
    source: Option<TagSource>,
) -> Result<DirectEvidenceOutcome, DirectError> {
    match candidate_selection(&candidates, coverage) {
        CandidateSelection::NoOwner => Ok(DirectEvidenceOutcome::DirectCandidates {
            selected: None,
            candidates: candidates.into_boxed_slice(),
            conflicts: Box::new([]),
            coverage,
            source,
        }),
        CandidateSelection::Conflicting => Ok(DirectEvidenceOutcome::Conflicting {
            candidates: candidates.into_boxed_slice(),
            coverage,
            source,
            reason: ConflictReason::EqualPriorityConflict,
        }),
        CandidateSelection::Selected(minimum) => {
            let selected = select_minimum_candidate(&candidates, minimum)?;
            let lower_candidates = lower_candidates(&candidates, minimum);
            let conflicts = if lower_candidates.is_empty() {
                Vec::new()
            } else {
                vec![Conflict {
                    selected_owner: selected.owner.clone(),
                    selected_priority: selected.priority,
                    lower_candidates: lower_candidates.into_boxed_slice(),
                }]
            };
            Ok(DirectEvidenceOutcome::DirectCandidates {
                selected: Some(selected),
                candidates: candidates.into_boxed_slice(),
                conflicts: conflicts.into_boxed_slice(),
                coverage,
                source,
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CandidateSelection {
    Selected(u8),
    Conflicting,
    NoOwner,
}

fn candidate_selection(
    candidates: &[DirectCandidate],
    coverage: TagCoverage,
) -> CandidateSelection {
    let minimum = minimum_candidate_priority(candidates);
    let conflict = minimum.is_some_and(|rank| has_top_priority_conflict(candidates, rank));
    let override_rank = strategy_rank(candidates, OwnershipStrategy::ExplicitOverride);
    let tag_rank = strategy_rank(candidates, OwnershipStrategy::Tags);
    let override_rank_value = override_rank.unwrap_or(u8::MAX);
    let tag_rank_value = tag_rank.unwrap_or(u8::MAX);
    let code = super::owner::decision::candidate_selection_code(
        override_rank.is_some(),
        override_rank_value,
        tag_rank.is_some(),
        tag_rank_value,
        coverage == TagCoverage::Complete,
        conflict,
    );
    match code {
        0 => match (override_rank, tag_rank) {
            (Some(rank), _) => CandidateSelection::Selected(rank),
            (None, Some(rank)) => CandidateSelection::Selected(rank),
            (None, None) => CandidateSelection::NoOwner,
        },
        1 => tag_rank.map_or(CandidateSelection::NoOwner, CandidateSelection::Selected),
        2 | 4 => CandidateSelection::NoOwner,
        _ => CandidateSelection::Conflicting,
    }
}

fn strategy_rank(candidates: &[DirectCandidate], strategy: OwnershipStrategy) -> Option<u8> {
    candidates
        .iter()
        .find(|candidate| candidate.strategy == strategy)
        .map(|candidate| candidate.priority.rank())
}

fn minimum_candidate_priority(candidates: &[DirectCandidate]) -> Option<u8> {
    candidates
        .iter()
        .map(|candidate| candidate.priority.rank())
        .reduce(decision::minimum_priority)
}

fn has_top_priority_conflict(candidates: &[DirectCandidate], minimum: u8) -> bool {
    let top_owners = candidates
        .iter()
        .filter(|candidate| candidate.priority.rank() == minimum)
        .map(|candidate| candidate.owner.as_str());
    let mut inner_top_owners = top_owners;
    let Some(first) = inner_top_owners.next() else {
        return false;
    };
    inner_top_owners.any(|owner| decision::owners_conflict(first, owner))
}

fn select_minimum_candidate(
    candidates: &[DirectCandidate],
    minimum: u8,
) -> Result<DirectCandidate, DirectError> {
    let mut selected = candidates
        .iter()
        .find(|candidate| candidate.priority.rank() == minimum)
        .cloned()
        .ok_or(DirectError::InvalidOverride)?;
    selected.facts = merge_top_facts(candidates, minimum, &selected.owner);
    Ok(selected)
}

fn merge_top_facts(
    candidates: &[DirectCandidate],
    minimum: u8,
    owner: &OwnerId,
) -> Box<[SupportingFact]> {
    candidates
        .iter()
        .filter(|candidate| candidate.priority.rank() == minimum && candidate.owner == *owner)
        .flat_map(|candidate| candidate.facts.iter().cloned())
        .collect::<Vec<_>>()
        .into_boxed_slice()
}

fn lower_candidates(candidates: &[DirectCandidate], minimum: u8) -> Vec<DirectCandidate> {
    candidates
        .iter()
        .filter(|candidate| {
            decision::priority_is_lower_precedence(candidate.priority.rank(), minimum)
        })
        .cloned()
        .map(mark_lower_candidate)
        .collect()
}

fn mark_lower_candidate(mut candidate: DirectCandidate) -> DirectCandidate {
    candidate
        .facts
        .iter_mut()
        .for_each(|fact| fact.description = FactCode::LowerCandidateVisible);
    candidate
}

fn owner_id_shape(value: &str) -> (usize, bool) {
    value.chars().fold((0usize, false), |(chars, control), ch| {
        (
            chars.saturating_add(1).min(MAX_OWNER_ID_CHARS + 1),
            control || ch.is_control(),
        )
    })
}

fn source_ref_shape(value: &str) -> (usize, usize, bool) {
    value
        .chars()
        .fold((0usize, 0usize, false), |(chars, bytes, control), ch| {
            (
                chars.saturating_add(1).min(MAX_SOURCE_REF_CHARS + 1),
                bytes
                    .saturating_add(ch.len_utf8())
                    .min(MAX_SOURCE_REF_CHARS + 1),
                control || ch.is_control(),
            )
        })
}

fn validate_owner_id(value: &str) -> Result<(), DirectError> {
    if value.len() > MAX_OWNER_ID_BYTES {
        return Err(DirectError::InvalidOwnerId);
    }
    let (chars, has_control) = owner_id_shape(value);
    if !decision::owner_id_admitted(chars, MAX_OWNER_ID_CHARS, has_control) {
        return Err(DirectError::InvalidOwnerId);
    }
    Ok(())
}

fn valid_tag_key(value: &str) -> bool {
    !value.is_empty()
        && value.chars().count() <= MAX_TAG_KEY_CHARS
        && !value.chars().any(char::is_control)
}

fn unknown(
    reason: UnknownReason,
    coverage: TagCoverage,
    source: Option<TagSource>,
) -> DirectEvidenceOutcome {
    DirectEvidenceOutcome::Unknown {
        reason,
        coverage,
        source,
    }
}

fn coverage_reason(coverage: TagCoverage) -> UnknownReason {
    match coverage {
        TagCoverage::Complete | TagCoverage::Unobserved => UnknownReason::TagReadUnobserved,
        TagCoverage::Partial => UnknownReason::TagReadPartial,
        TagCoverage::Failed => UnknownReason::TagReadFailed,
    }
}
