mod finalize;
mod rejections;
use self::finalize::{append_similar_name_rejections, finish_groups};
use self::rejections::{candidate_conflict, candidate_conflict_at_rank};
use super::decision;
use super::{
    AppError, ApplicationCandidateRef, ApplicationEvidenceGap, ApplicationEvidenceSource,
    ApplicationGroupingOutcome, ApplicationMember, ApplicationMembershipInput,
    ApplicationProvenance, ApplicationRejection, ApprovedMapping, CatalogCoverage, EnvironmentId,
    EvidenceCoverage, MAX_APPLICATION_EVIDENCE_ITEMS, MAX_APPLICATION_INPUTS,
    MAX_APPLICATIONS_PER_WORKLOAD, MAX_SOURCE_REF_BYTES, ServiceCatalogRef, ServiceId,
    StackRelationship,
};
use crate::ownership::u01::{OwnershipPolicy, OwnershipStrategy};
use inventory_core::inventory::ResourceKey;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone)]
struct Candidate {
    application_id: super::ApplicationId,
    environment_id: Option<EnvironmentId>,
    service_id: ServiceId,
    strategy: OwnershipStrategy,
    rank: u8,
    provenance: ApplicationProvenance,
}

impl Candidate {
    fn key(&self) -> (super::ApplicationId, Option<EnvironmentId>, ServiceId) {
        (
            self.application_id.clone(),
            self.environment_id.clone(),
            self.service_id.clone(),
        )
    }

    fn reference(&self) -> ApplicationCandidateRef {
        ApplicationCandidateRef {
            application_id: self.application_id.clone(),
            environment_id: self.environment_id.clone(),
            service_id: self.service_id.clone(),
            provenance: self.provenance.clone(),
        }
    }
}

#[derive(Default)]
struct GroupAccumulator {
    members: Vec<ApplicationMember>,
    provenance: Vec<(ResourceKey, ApplicationProvenance)>,
}

impl GroupAccumulator {
    fn remove(&mut self, resource: &ResourceKey) {
        self.members.retain(|member| &member.resource != resource);
        self.provenance
            .retain(|(member_resource, _)| member_resource != resource);
    }

    fn add(&mut self, member: ApplicationMember, candidate: &Candidate) -> Result<(), AppError> {
        if self
            .members
            .iter()
            .any(|existing| existing.resource == member.resource)
        {
            return Err(AppError::DuplicateMember);
        }
        let resource = member.resource.clone();
        self.members.push(member);
        insert_unique(&mut self.provenance, resource, candidate.provenance.clone());
        Ok(())
    }
}

fn insert_unique(
    provenance: &mut Vec<(ResourceKey, ApplicationProvenance)>,
    resource: ResourceKey,
    candidate: ApplicationProvenance,
) {
    if !provenance.iter().any(|(existing_resource, existing)| {
        existing_resource == &resource && existing == &candidate
    }) {
        provenance.push((resource, candidate));
    }
}

type ServiceEnvironment = (ServiceId, Option<EnvironmentId>);
type SeenServiceMembers = Vec<(Candidate, Vec<ApplicationCandidateRef>, ResourceKey)>;
type SeenServiceApps = BTreeMap<ServiceEnvironment, SeenServiceMembers>;
type ConflictingServiceCandidates = BTreeMap<ServiceEnvironment, BTreeSet<ApplicationCandidateRef>>;
type ConflictingServiceResources = BTreeMap<ServiceEnvironment, BTreeSet<ResourceKey>>;

struct ApplicationSources<'a> {
    catalog: &'a ServiceCatalogRef,
    mappings: &'a [ApprovedMapping],
    stacks: &'a [StackRelationship],
    policy: &'a OwnershipPolicy,
}

struct CatalogCandidates<'a> {
    rejected: &'a mut Vec<ApplicationRejection>,
    seen_conflicts: &'a mut BTreeSet<ServiceEnvironment>,
    candidates: &'a mut Vec<Candidate>,
}

struct CatalogCandidateInput<'a> {
    input: &'a ApplicationMembershipInput,
    catalog: &'a ServiceCatalogRef,
    entry: &'a super::CatalogEntry,
    policy: &'a OwnershipPolicy,
}

struct GroupingState {
    catalog_coverage: CatalogCoverage,
    groups: BTreeMap<(super::ApplicationId, Option<EnvironmentId>, ServiceId), GroupAccumulator>,
    rejected: Vec<ApplicationRejection>,
    unknown: Vec<ResourceKey>,
    conflicting_resources: BTreeSet<ResourceKey>,
    conflicting_service_candidates: ConflictingServiceCandidates,
    conflicting_service_resources: ConflictingServiceResources,
    evidence_gaps: Vec<ApplicationEvidenceGap>,
    applications: BTreeSet<super::ApplicationId>,
    seen_service_apps: SeenServiceApps,
    conflicting_service_keys: BTreeSet<(ServiceId, Option<EnvironmentId>)>,
}

impl Default for GroupingState {
    fn default() -> Self {
        Self {
            catalog_coverage: CatalogCoverage::Complete,
            groups: BTreeMap::new(),
            rejected: Vec::new(),
            unknown: Vec::new(),
            conflicting_resources: BTreeSet::new(),
            conflicting_service_candidates: BTreeMap::new(),
            conflicting_service_resources: BTreeMap::new(),
            evidence_gaps: Vec::new(),
            applications: BTreeSet::new(),
            seen_service_apps: BTreeMap::new(),
            conflicting_service_keys: BTreeSet::new(),
        }
    }
}

fn append_service_conflict_rejections(
    candidates: ConflictingServiceCandidates,
    resources: ConflictingServiceResources,
    rejected: &mut Vec<ApplicationRejection>,
) {
    for (service_environment, references) in candidates {
        let Some(present_resources) = resources.get(&service_environment) else {
            continue;
        };
        rejected.push(ApplicationRejection::ConflictingServiceMembership {
            service_id: service_environment.0.clone(),
            environment_id: service_environment.1.clone(),
            resources: present_resources
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .into_boxed_slice(),
            candidates: references
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        });
    }
}

fn select_for_input(
    input: &ApplicationMembershipInput,
    sources: &ApplicationSources<'_>,
    rejected: &mut Vec<ApplicationRejection>,
) -> Result<(Option<usize>, Vec<Candidate>), AppError> {
    let rejection_start = rejected.len();
    let mut candidates = collect_candidates(input, sources, rejected)?;
    let catalog_conflict = rejected.iter().skip(rejection_start).any(|rejection| {
        matches!(
            rejection,
            ApplicationRejection::ConflictingCatalogDeclaration { resource, .. }
                if resource == &input.resource
        )
    });
    let catalog_conflict_rank = rank_for(sources.policy, OwnershipStrategy::Application)?;
    if catalog_conflict
        && !candidates
            .iter()
            .any(|candidate| decision::rank_precedes(candidate.rank, catalog_conflict_rank))
    {
        if !candidates.is_empty() {
            rejected.push(candidate_conflict(input, &candidates));
        }
        return Ok((None, candidates));
    }
    candidates.sort_by(candidate_order);
    let selected_index = select_candidate_index(input, &candidates, rejected)?;
    Ok((selected_index, candidates))
}

fn track_candidate_applications(
    applications: &mut BTreeSet<super::ApplicationId>,
    candidates: &[Candidate],
    rejections: &[ApplicationRejection],
) -> Result<(), AppError> {
    for candidate in candidates {
        insert_application_id(applications, &candidate.application_id)?;
    }
    for rejection in rejections {
        let references = match rejection {
            ApplicationRejection::ConflictingCatalogDeclaration {
                candidates: next_candidates,
                ..
            }
            | ApplicationRejection::ConflictingMembershipCandidates {
                candidates: next_candidates,
                ..
            }
            | ApplicationRejection::ConflictingServiceMembership {
                candidates: next_candidates,
                ..
            } => next_candidates.as_ref(),
            ApplicationRejection::SimilarNameOnly { .. }
            | ApplicationRejection::UnverifiedMapping { .. }
            | ApplicationRejection::UnverifiedStackRelation { .. }
            | ApplicationRejection::UndeclaredCatalogEntry { .. } => &[],
        };
        for candidate in references {
            insert_application_id(applications, candidate.application_id())?;
        }
    }
    Ok(())
}

fn insert_application_id(
    applications: &mut BTreeSet<super::ApplicationId>,
    application_id: &super::ApplicationId,
) -> Result<(), AppError> {
    applications.insert(application_id.clone());
    if applications.len() > MAX_APPLICATIONS_PER_WORKLOAD {
        return Err(AppError::TooManyApplications {
            observed: applications.len(),
            max: MAX_APPLICATIONS_PER_WORKLOAD,
        });
    }
    Ok(())
}

impl GroupingState {
    fn process_input(
        &mut self,
        input: &ApplicationMembershipInput,
        sources: &ApplicationSources<'_>,
    ) -> Result<(), AppError> {
        collect_input_gaps(input, sources.catalog.coverage, &mut self.evidence_gaps);
        let rejection_start = self.rejected.len();
        let (selected_index, candidates) = select_for_input(input, sources, &mut self.rejected)?;
        let rejections = self
            .rejected
            .get(rejection_start..)
            .ok_or(AppError::InvalidPolicy)?;
        track_candidate_applications(&mut self.applications, &candidates, rejections)?;
        if self.record_selection(input, selected_index, &candidates, sources)? {
            return Ok(());
        }
        self.record_unknown(input);
        Ok(())
    }

    fn record_selection(
        &mut self,
        input: &ApplicationMembershipInput,
        selected_index: Option<usize>,
        candidates: &[Candidate],
        sources: &ApplicationSources<'_>,
    ) -> Result<bool, AppError> {
        let Some(selected) = selected_index.and_then(|index| candidates.get(index)) else {
            return Ok(false);
        };
        if decision::membership_evidence_decision(
            input.mapping_coverage.is_complete(),
            rank_for(sources.policy, OwnershipStrategy::Tags)?,
            input.stack_coverage.is_complete(),
            rank_for(sources.policy, OwnershipStrategy::Stack)?,
            sources.catalog.coverage.is_complete(),
            rank_for(sources.policy, OwnershipStrategy::Application)?,
            selected.rank,
        ) == decision::MembershipEvidenceDecision::Unknown
        {
            return Ok(false);
        }
        self.record_candidate(input, selected, candidates)?;
        Ok(true)
    }

    fn record_unknown(&mut self, input: &ApplicationMembershipInput) {
        self.unknown.push(input.resource.clone());
        let has_conflict = self.rejected.iter().any(|rejection| match rejection {
            ApplicationRejection::ConflictingCatalogDeclaration { resource, .. }
            | ApplicationRejection::ConflictingMembershipCandidates { resource, .. } => {
                resource == &input.resource
            }
            ApplicationRejection::ConflictingServiceMembership { resources, .. } => resources
                .iter()
                .any(|candidate| candidate == &input.resource),
            ApplicationRejection::SimilarNameOnly { .. }
            | ApplicationRejection::UnverifiedMapping { .. }
            | ApplicationRejection::UnverifiedStackRelation { .. }
            | ApplicationRejection::UndeclaredCatalogEntry { .. } => false,
        });
        if has_conflict {
            self.conflicting_resources.insert(input.resource.clone());
        }
    }

    fn record_candidate(
        &mut self,
        input: &ApplicationMembershipInput,
        selected: &Candidate,
        candidates: &[Candidate],
    ) -> Result<(), AppError> {
        let service_environment = (selected.service_id.clone(), selected.environment_id.clone());
        if self.conflicting_service_keys.contains(&service_environment) {
            self.accumulate_service_conflict(input, selected, candidates, &service_environment)?;
            return Ok(());
        }
        let conflicts = self
            .seen_service_apps
            .get(&service_environment)
            .is_some_and(|members| {
                members
                    .iter()
                    .any(|(previous, _, _)| previous.application_id != selected.application_id)
            });
        if conflicts {
            self.invalidate_service_group(input, selected, candidates, &service_environment)?;
            return Ok(());
        }
        self.seen_service_apps
            .entry(service_environment.clone())
            .or_default()
            .push((
                selected.clone(),
                candidates.iter().map(Candidate::reference).collect(),
                input.resource.clone(),
            ));
        self.add_group_member(input, selected, candidates)
    }

    fn invalidate_service_group(
        &mut self,
        input: &ApplicationMembershipInput,
        selected: &Candidate,
        candidates: &[Candidate],
        service_environment: &ServiceEnvironment,
    ) -> Result<(), AppError> {
        self.conflicting_service_keys
            .insert(service_environment.clone());
        self.accumulate_service_conflict(input, selected, candidates, service_environment)
    }

    fn accumulate_service_conflict(
        &mut self,
        input: &ApplicationMembershipInput,
        selected: &Candidate,
        candidates: &[Candidate],
        service_environment: &ServiceEnvironment,
    ) -> Result<(), AppError> {
        let Some(members) = self.seen_service_apps.get_mut(service_environment) else {
            return Ok(());
        };
        let is_new_resource = !members
            .iter()
            .any(|(_, _, resource)| resource == &input.resource);
        let member_candidates: Vec<ApplicationCandidateRef> =
            candidates.iter().map(Candidate::reference).collect();
        if is_new_resource {
            members.push((
                selected.clone(),
                member_candidates.clone(),
                input.resource.clone(),
            ));
        }
        let is_first_conflict = !self
            .conflicting_service_candidates
            .contains_key(service_environment);
        let references = self
            .conflicting_service_candidates
            .entry(service_environment.clone())
            .or_default();
        let resources = self
            .conflicting_service_resources
            .entry(service_environment.clone())
            .or_default();
        if is_first_conflict {
            for (_, current_member_candidates, _) in members.iter() {
                references.extend(current_member_candidates.iter().cloned());
            }
        } else {
            references.extend(member_candidates);
        }
        for (previous, _, resource) in members.iter() {
            resources.insert(resource.clone());
            if !self.conflicting_resources.contains(resource) {
                remove_member(&mut self.groups, previous, resource);
                self.conflicting_resources.insert(resource.clone());
                self.unknown.push(resource.clone());
            }
        }
        if is_new_resource {
            references.extend(candidates.iter().map(Candidate::reference));
        }
        resources.insert(input.resource.clone());
        for candidate in references.iter() {
            insert_application_id(&mut self.applications, candidate.application_id())?;
        }
        if is_new_resource {
            self.conflicting_resources.insert(input.resource.clone());
            self.unknown.push(input.resource.clone());
        }
        Ok(())
    }

    fn add_group_member(
        &mut self,
        input: &ApplicationMembershipInput,
        selected: &Candidate,
        candidates: &[Candidate],
    ) -> Result<(), AppError> {
        insert_application_id(&mut self.applications, &selected.application_id)?;
        let key = selected.key();
        let member = ApplicationMember {
            resource: input.resource.clone(),
            region: input.resource.region.as_str().to_owned(),
            provenance: selected.provenance.clone(),
        };
        let group = self.groups.entry(key).or_default();
        group.add(member, selected)?;
        insert_related_provenance(group, input, selected, candidates);
        Ok(())
    }

    fn finish(
        mut self,
        inputs: &[ApplicationMembershipInput],
    ) -> Result<ApplicationGroupingOutcome, AppError> {
        append_service_conflict_rejections(
            std::mem::take(&mut self.conflicting_service_candidates),
            std::mem::take(&mut self.conflicting_service_resources),
            &mut self.rejected,
        );
        append_similar_name_rejections(
            inputs,
            &self.unknown,
            self.catalog_coverage,
            &mut self.rejected,
        )?;
        Ok(finish_groups(self, inputs))
    }
}

pub fn group_applications(
    inputs: &[ApplicationMembershipInput],
    catalog: &ServiceCatalogRef,
    mappings: &[ApprovedMapping],
    stacks: &[StackRelationship],
    policy: &OwnershipPolicy,
) -> Result<ApplicationGroupingOutcome, AppError> {
    validate_batch(inputs, catalog, mappings, stacks, policy)?;
    validate_unique_resources(inputs)?;
    let sources = ApplicationSources {
        catalog,
        mappings,
        stacks,
        policy,
    };
    let mut state = GroupingState {
        catalog_coverage: catalog.coverage,
        ..GroupingState::default()
    };
    for input in inputs {
        state.process_input(input, &sources)?;
    }
    state.finish(inputs)
}

fn validate_unique_resources(inputs: &[ApplicationMembershipInput]) -> Result<(), AppError> {
    let mut seen_resources = BTreeSet::new();
    if inputs
        .iter()
        .any(|input| !seen_resources.insert(input.resource.clone()))
    {
        Err(AppError::DuplicateMember)
    } else {
        Ok(())
    }
}

fn remove_member(
    groups: &mut BTreeMap<
        (super::ApplicationId, Option<EnvironmentId>, ServiceId),
        GroupAccumulator,
    >,
    candidate: &Candidate,
    resource: &ResourceKey,
) {
    let key = candidate.key();
    if let Some(group) = groups.get_mut(&key) {
        group.remove(resource);
    }
    if groups
        .get(&key)
        .is_some_and(|group| group.members.is_empty())
    {
        groups.remove(&key);
    }
}

fn validate_batch(
    inputs: &[ApplicationMembershipInput],
    catalog: &ServiceCatalogRef,
    mappings: &[ApprovedMapping],
    stacks: &[StackRelationship],
    policy: &OwnershipPolicy,
) -> Result<(), AppError> {
    if inputs.len() > MAX_APPLICATION_INPUTS {
        return Err(AppError::TooManyInputs);
    }
    if mappings.len() > MAX_APPLICATION_EVIDENCE_ITEMS
        || stacks.len() > MAX_APPLICATION_EVIDENCE_ITEMS
    {
        return Err(AppError::TooManyEvidenceItems);
    }
    for strategy in [
        OwnershipStrategy::Application,
        OwnershipStrategy::Tags,
        OwnershipStrategy::Stack,
    ] {
        if policy.rank_of(strategy).is_none() {
            return Err(AppError::InvalidPolicy);
        }
    }
    let item_count = inputs.iter().try_fold(0usize, |total, input| {
        total
            .checked_add(input.catalog_entries.len())
            .and_then(|count| count.checked_add(input.approved_mappings.len()))
            .and_then(|count| count.checked_add(input.stack_relations.len()))
            .filter(|count| *count <= MAX_APPLICATION_EVIDENCE_ITEMS)
            .ok_or(AppError::TooManyEvidenceItems)
    })?;
    let all_evidence_count = item_count
        .checked_add(catalog.entries.len())
        .and_then(|count| count.checked_add(mappings.len()))
        .and_then(|count| count.checked_add(stacks.len()))
        .ok_or(AppError::TooManyEvidenceItems)?;
    if all_evidence_count > MAX_APPLICATION_EVIDENCE_ITEMS {
        return Err(AppError::TooManyEvidenceItems);
    }
    Ok(())
}

fn collect_input_gaps(
    input: &ApplicationMembershipInput,
    catalog_coverage: CatalogCoverage,
    output: &mut Vec<ApplicationEvidenceGap>,
) {
    let inner_catalog_coverage = match catalog_coverage {
        CatalogCoverage::Complete => EvidenceCoverage::Complete,
        CatalogCoverage::Partial => EvidenceCoverage::Partial,
        CatalogCoverage::Failed => EvidenceCoverage::Failed,
        CatalogCoverage::Unobserved => EvidenceCoverage::Unobserved,
    };
    if !inner_catalog_coverage.is_complete() {
        output.push(ApplicationEvidenceGap {
            resource: input.resource.clone(),
            source: ApplicationEvidenceSource::ServiceCatalog,
            coverage: inner_catalog_coverage,
        });
    }
    if !input.mapping_coverage.is_complete() {
        output.push(ApplicationEvidenceGap {
            resource: input.resource.clone(),
            source: ApplicationEvidenceSource::ApprovedTagMapping,
            coverage: input.mapping_coverage,
        });
    }
    if !input.stack_coverage.is_complete() {
        output.push(ApplicationEvidenceGap {
            resource: input.resource.clone(),
            source: ApplicationEvidenceSource::StackRelationship,
            coverage: input.stack_coverage,
        });
    }
}

fn collect_candidates(
    input: &ApplicationMembershipInput,
    sources: &ApplicationSources<'_>,
    rejected: &mut Vec<ApplicationRejection>,
) -> Result<Vec<Candidate>, AppError> {
    let mut candidates = collect_catalog_candidates(input, sources, rejected)?;
    let mut context = MappingCandidateContext {
        input,
        mappings: sources.mappings,
        policy: sources.policy,
        rejected,
        candidates: &mut candidates,
    };
    collect_mapping_candidates(&mut context)?;
    collect_stack_candidates(&mut context, sources.stacks)?;
    if candidates.len() > MAX_APPLICATION_EVIDENCE_ITEMS {
        return Err(AppError::TooManyEvidenceItems);
    }
    Ok(candidates)
}

fn collect_catalog_candidates(
    input: &ApplicationMembershipInput,
    sources: &ApplicationSources<'_>,
    rejected: &mut Vec<ApplicationRejection>,
) -> Result<Vec<Candidate>, AppError> {
    let catalog = sources.catalog;
    let policy = sources.policy;
    let mut candidates = Vec::new();
    let mut seen_entries: Vec<&super::CatalogEntry> = Vec::new();
    let mut seen_conflicts = BTreeSet::new();
    for entry in input.catalog_entries.iter() {
        if seen_entries.contains(&entry) {
            continue;
        }
        seen_entries.push(entry);
        catalog_candidates_for_entry(
            &CatalogCandidateInput {
                input,
                catalog,
                entry,
                policy,
            },
            &mut CatalogCandidates {
                rejected,
                seen_conflicts: &mut seen_conflicts,
                candidates: &mut candidates,
            },
        )?;
    }
    Ok(candidates)
}

fn catalog_candidates_for_entry(
    source: &CatalogCandidateInput<'_>,
    state: &mut CatalogCandidates,
) -> Result<(), AppError> {
    let CatalogCandidateInput {
        input,
        catalog,
        entry,
        policy,
    } = *source;
    if entry.catalog_id != catalog.catalog_id {
        if catalog.coverage.is_complete() {
            state.rejected.push(undeclared_catalog_entry(input, entry));
        }
        return Ok(());
    }
    let declarations = catalog.entries.iter().filter(|declared| {
        declared.service_id == entry.service_id && declared.environment_id == entry.environment_id
    });
    let has_competing_declaration = catalog.entries.iter().any(|declared| {
        declared.service_id == entry.service_id
            && declared.environment_id == entry.environment_id
            && declared.application_id != entry.application_id
    });
    if has_competing_declaration {
        let key = (entry.service_id.clone(), entry.environment_id.clone());
        if state.seen_conflicts.insert(key) {
            state
                .rejected
                .push(ApplicationRejection::ConflictingCatalogDeclaration {
                    resource: input.resource.clone(),
                    candidates: catalog_conflict_refs(input, catalog, entry).into_boxed_slice(),
                });
        }
        return Ok(());
    }
    if !catalog.contains(entry) {
        if !catalog.coverage.is_complete() {
            return Ok(());
        }
        state.rejected.push(undeclared_catalog_entry(input, entry));
        return Ok(());
    }
    for declared in declarations {
        if state.candidates.len() >= MAX_APPLICATION_EVIDENCE_ITEMS {
            return Err(AppError::TooManyEvidenceItems);
        }
        state.candidates.push(Candidate {
            application_id: declared.application_id.clone(),
            environment_id: declared.environment_id.clone(),
            service_id: declared.service_id.clone(),
            strategy: OwnershipStrategy::Application,
            rank: rank_for(policy, OwnershipStrategy::Application)?,
            provenance: ApplicationProvenance::DeclaredServiceCatalog {
                catalog_id: declared.catalog_id.clone(),
                service_id: declared.service_id.as_str().to_owned(),
                source_ref: declared.source_ref.clone(),
            },
        });
    }
    Ok(())
}

fn undeclared_catalog_entry(
    input: &ApplicationMembershipInput,
    entry: &super::CatalogEntry,
) -> ApplicationRejection {
    ApplicationRejection::UndeclaredCatalogEntry {
        resource: input.resource.clone(),
        catalog_id: entry.catalog_id.clone(),
        service_id: entry.service_id.clone(),
    }
}

fn catalog_conflict_refs(
    input: &ApplicationMembershipInput,
    catalog: &ServiceCatalogRef,
    target: &super::CatalogEntry,
) -> Vec<ApplicationCandidateRef> {
    let mut references = catalog_candidate_refs(catalog, target);
    for entry in input.catalog_entries.iter().filter(|entry| {
        entry.service_id == target.service_id && entry.environment_id == target.environment_id
    }) {
        let reference = ApplicationCandidateRef {
            application_id: entry.application_id.clone(),
            environment_id: entry.environment_id.clone(),
            service_id: entry.service_id.clone(),
            provenance: ApplicationProvenance::DeclaredServiceCatalog {
                catalog_id: entry.catalog_id.clone(),
                service_id: entry.service_id.as_str().to_owned(),
                source_ref: entry.source_ref.clone(),
            },
        };
        if !references.contains(&reference) {
            references.push(reference);
        }
    }
    references.sort();
    references.dedup();
    references
}

fn catalog_candidate_refs(
    catalog: &ServiceCatalogRef,
    entry: &super::CatalogEntry,
) -> Vec<ApplicationCandidateRef> {
    catalog
        .entries
        .iter()
        .filter(|declared| {
            declared.service_id == entry.service_id
                && declared.environment_id == entry.environment_id
        })
        .map(|declared| ApplicationCandidateRef {
            application_id: declared.application_id.clone(),
            environment_id: declared.environment_id.clone(),
            service_id: declared.service_id.clone(),
            provenance: ApplicationProvenance::DeclaredServiceCatalog {
                catalog_id: declared.catalog_id.clone(),
                service_id: declared.service_id.as_str().to_owned(),
                source_ref: declared.source_ref.clone(),
            },
        })
        .collect()
}

struct MappingCandidateContext<'a> {
    input: &'a ApplicationMembershipInput,
    mappings: &'a [ApprovedMapping],
    policy: &'a OwnershipPolicy,
    rejected: &'a mut Vec<ApplicationRejection>,
    candidates: &'a mut Vec<Candidate>,
}

fn collect_mapping_candidates(context: &mut MappingCandidateContext<'_>) -> Result<(), AppError> {
    for mapping in context.input.approved_mappings.iter() {
        collect_mapping_candidate(context, mapping)?;
    }
    Ok(())
}

fn collect_mapping_candidate(
    context: &mut MappingCandidateContext<'_>,
    mapping: &ApprovedMapping,
) -> Result<(), AppError> {
    let approved = context.mappings.iter().any(|approved| approved == mapping);
    let valid_source = mapping.source_ref.as_str().len() <= MAX_SOURCE_REF_BYTES;
    if !decision::mapping_authorized(valid_source, approved, mapping.verified) {
        reject_unverified_mapping(context.input, context.rejected, mapping, valid_source);
        return Ok(());
    }
    context.candidates.push(Candidate {
        application_id: mapping.application_id.clone(),
        environment_id: mapping.environment_id.clone(),
        service_id: mapping.service_id.clone(),
        strategy: OwnershipStrategy::Tags,
        rank: rank_for(context.policy, OwnershipStrategy::Tags)?,
        provenance: ApplicationProvenance::ApprovedTagMapping {
            mapping_id: mapping.mapping_id.clone(),
            source_ref: mapping.source_ref.clone(),
        },
    });
    Ok(())
}

fn reject_unverified_mapping(
    input: &ApplicationMembershipInput,
    rejected: &mut Vec<ApplicationRejection>,
    mapping: &ApprovedMapping,
    valid_source: bool,
) {
    if !valid_source || !mapping.verified || input.mapping_coverage.is_complete() {
        rejected.push(ApplicationRejection::UnverifiedMapping {
            resource: input.resource.clone(),
            mapping_id: mapping.mapping_id.clone(),
        });
    }
}

fn collect_stack_candidates(
    context: &mut MappingCandidateContext<'_>,
    stacks: &[StackRelationship],
) -> Result<(), AppError> {
    let input = context.input;
    let rejected = &mut *context.rejected;
    let candidates = &mut *context.candidates;
    for relation in input.stack_relations.iter() {
        let Some(matched_stack) = stacks.iter().find(|stack| {
            decision::stack_authorized(
                relation.relation.as_str() == "ApplicationMember",
                true,
                stack
                    .resources
                    .iter()
                    .any(|resource| resource == &input.resource),
                !stack.source_ref.as_str().is_empty()
                    && stack.source_ref.as_str().len() <= MAX_SOURCE_REF_BYTES,
            ) && stack.stack_id == relation.stack_id
                && stack.application_id == relation.application_id
                && stack.service_id == relation.service_id
                && stack.environment_id == relation.environment_id
                && stack.source_ref == relation.source_ref
        }) else {
            if input.stack_coverage.is_complete() {
                rejected.push(ApplicationRejection::UnverifiedStackRelation {
                    resource: input.resource.clone(),
                    stack_id: relation.stack_id.clone(),
                });
            }
            continue;
        };
        candidates.push(Candidate {
            application_id: matched_stack.application_id.clone(),
            environment_id: matched_stack.environment_id.clone(),
            service_id: matched_stack.service_id.clone(),
            strategy: OwnershipStrategy::Stack,
            rank: rank_for(context.policy, OwnershipStrategy::Stack)?,
            provenance: ApplicationProvenance::StackRelation {
                relation: relation.relation.clone(),
                stack_id: matched_stack.stack_id.clone(),
                source_ref: matched_stack.source_ref.clone(),
            },
        });
    }
    Ok(())
}

fn rank_for(policy: &OwnershipPolicy, strategy: OwnershipStrategy) -> Result<u8, AppError> {
    policy
        .rank_of(strategy)
        .map(|priority| priority.rank())
        .ok_or(AppError::InvalidPolicy)
}

fn insert_related_provenance(
    group: &mut GroupAccumulator,
    input: &ApplicationMembershipInput,
    selected: &Candidate,
    candidates: &[Candidate],
) {
    for candidate in candidates
        .iter()
        .filter(|candidate| same_application_group(candidate, selected))
    {
        insert_unique(
            &mut group.provenance,
            input.resource.clone(),
            candidate.provenance.clone(),
        );
    }
}

fn same_application_group(left: &Candidate, right: &Candidate) -> bool {
    decision::membership_matches(
        true,
        left.application_id == right.application_id,
        left.service_id == right.service_id,
        left.environment_id == right.environment_id,
    )
}

fn candidate_order(left: &Candidate, right: &Candidate) -> std::cmp::Ordering {
    let left_key = (
        left.rank,
        left.application_id.as_str(),
        left.environment_id.as_ref().map(EnvironmentId::as_str),
        left.service_id.as_str(),
        left.provenance.sort_key(),
    );
    let right_key = (
        right.rank,
        right.application_id.as_str(),
        right.environment_id.as_ref().map(EnvironmentId::as_str),
        right.service_id.as_str(),
        right.provenance.sort_key(),
    );
    left_key.cmp(&right_key)
}

fn select_candidate_index(
    input: &ApplicationMembershipInput,
    candidates: &[Candidate],
    rejected: &mut Vec<ApplicationRejection>,
) -> Result<Option<usize>, AppError> {
    let Some(selected) = candidates.first() else {
        return Ok(None);
    };
    if tied_candidates_conflict(candidates, selected) {
        rejected.push(candidate_conflict_at_rank(input, candidates, selected.rank));
        return Ok(None);
    }
    if lower_candidate_conflicts(candidates, selected) {
        rejected.push(candidate_conflict(input, candidates));
    }
    Ok(Some(0))
}

fn tied_candidates_conflict(candidates: &[Candidate], selected: &Candidate) -> bool {
    let has_application = candidates
        .iter()
        .any(|candidate| candidate.strategy == OwnershipStrategy::Application);
    let has_mapping = candidates
        .iter()
        .any(|candidate| candidate.strategy == OwnershipStrategy::Tags);
    let has_stack = candidates
        .iter()
        .any(|candidate| candidate.strategy == OwnershipStrategy::Stack);
    let distinct_groups = candidates
        .iter()
        .take_while(|candidate| candidate.rank == selected.rank)
        .skip(1)
        .any(|candidate| !same_application_group(candidate, selected));
    decision::membership_decision(has_application, has_mapping, has_stack, distinct_groups)
        == decision::MembershipDecision::Conflicting
}

fn lower_candidate_conflicts(candidates: &[Candidate], selected: &Candidate) -> bool {
    candidates
        .iter()
        .skip(1)
        .any(|candidate| !same_application_group(candidate, selected))
}
