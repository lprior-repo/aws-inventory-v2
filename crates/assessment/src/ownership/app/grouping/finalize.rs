use super::super::{ApplicationGroup, MAX_SIMILAR_NAME_REJECTIONS};
use super::{
    AppError, ApplicationEvidenceGap, ApplicationGroupingOutcome, ApplicationMembershipInput,
    ApplicationProvenance, ApplicationRejection, BTreeMap, BTreeSet, CatalogCoverage,
    EnvironmentId, GroupAccumulator, GroupingState, ServiceId,
};
use inventory_core::inventory::ResourceKey;

pub(super) fn append_similar_name_rejections(
    inputs: &[ApplicationMembershipInput],
    unknown: &[ResourceKey],
    catalog_coverage: CatalogCoverage,
    rejected: &mut Vec<ApplicationRejection>,
) -> Result<(), AppError> {
    let unknown_resources: BTreeSet<&ResourceKey> = unknown.iter().collect();
    for left_index in 0..inputs.len() {
        let Some(left) = inputs.get(left_index) else {
            continue;
        };
        if !unknown_resources.contains(&left.resource) || !name_only_input(left, catalog_coverage) {
            continue;
        }
        for right in inputs.iter().skip(left_index.saturating_add(1)) {
            push_similar_name_rejection(
                &unknown_resources,
                catalog_coverage,
                left,
                right,
                rejected,
            )?;
        }
    }
    Ok(())
}

fn push_similar_name_rejection(
    unknown_resources: &BTreeSet<&ResourceKey>,
    catalog_coverage: CatalogCoverage,
    left: &ApplicationMembershipInput,
    right: &ApplicationMembershipInput,
    rejected: &mut Vec<ApplicationRejection>,
) -> Result<(), AppError> {
    if !unknown_resources.contains(&right.resource)
        || !name_only_input(right, catalog_coverage)
        || left.resource == right.resource
        || !normalized_names_match(&left.service_name, &right.service_name)
    {
        return Ok(());
    }
    if rejected.len() >= MAX_SIMILAR_NAME_REJECTIONS {
        return Err(AppError::TooManySimilarNameRejections);
    }
    let (first, second) = if left.resource <= right.resource {
        (left, right)
    } else {
        (right, left)
    };
    rejected.push(ApplicationRejection::SimilarNameOnly {
        names: [first.service_name.clone(), second.service_name.clone()],
        regions: [
            first.resource.region.as_str().to_owned(),
            second.resource.region.as_str().to_owned(),
        ],
        resources: [first.resource.clone(), second.resource.clone()],
    });
    Ok(())
}

fn name_only_input(input: &ApplicationMembershipInput, catalog_coverage: CatalogCoverage) -> bool {
    catalog_coverage.is_complete()
        && input.mapping_coverage.is_complete()
        && input.stack_coverage.is_complete()
        && input.catalog_entries.is_empty()
        && input.approved_mappings.is_empty()
        && input.stack_relations.is_empty()
}

fn normalized_names_match(left: &str, right: &str) -> bool {
    let mut left_chars = left
        .bytes()
        .filter(|byte| byte.is_ascii_alphanumeric())
        .map(|byte| byte.to_ascii_lowercase());
    let mut right_chars = right
        .bytes()
        .filter(|byte| byte.is_ascii_alphanumeric())
        .map(|byte| byte.to_ascii_lowercase());
    let (Some(left_first), Some(right_first)) = (left_chars.next(), right_chars.next()) else {
        return false;
    };
    left_first == right_first && left_chars.eq(right_chars)
}

pub(super) fn finish_groups(
    state: GroupingState,
    inputs: &[ApplicationMembershipInput],
) -> ApplicationGroupingOutcome {
    let GroupingState {
        groups,
        mut rejected,
        mut unknown,
        conflicting_resources,
        mut evidence_gaps,
        catalog_coverage,
        ..
    } = state;
    normalize_unknown(&mut unknown);
    normalize_evidence_gaps(&mut evidence_gaps);
    rejected.sort();
    let mut evaluated_resources = inputs
        .iter()
        .map(|input| input.resource.clone())
        .collect::<Vec<_>>();
    evaluated_resources.sort();
    let inner_groups = finalize_groups(groups);
    let mut group_indices = vec![None; evaluated_resources.len()];
    for (group_index, group) in inner_groups.iter().enumerate() {
        assign_group_indices(&evaluated_resources, &mut group_indices, group_index, group);
    }
    ApplicationGroupingOutcome {
        groups: inner_groups.into_boxed_slice(),
        rejected: rejected.into_boxed_slice(),
        unknown: unknown.into_boxed_slice(),
        evaluated_resources: evaluated_resources.into_boxed_slice(),
        group_indices: group_indices.into_boxed_slice(),
        conflicting_resources: conflicting_resources
            .into_iter()
            .collect::<Vec<_>>()
            .into_boxed_slice(),
        evidence_gaps: evidence_gaps.into_boxed_slice(),
        catalog_coverage,
    }
}

fn assign_group_indices(
    evaluated_resources: &[ResourceKey],
    group_indices: &mut [Option<usize>],
    group_index: usize,
    group: &ApplicationGroup,
) {
    for member in &group.members {
        if let Ok(resource_index) = evaluated_resources.binary_search(&member.resource)
            && let Some(group_slot) = group_indices.get_mut(resource_index)
        {
            *group_slot = Some(group_index);
        }
    }
}

fn finalize_groups(
    groups: BTreeMap<
        (
            super::super::ApplicationId,
            Option<EnvironmentId>,
            ServiceId,
        ),
        GroupAccumulator,
    >,
) -> Vec<ApplicationGroup> {
    groups
        .into_iter()
        .map(
            |((application_id, environment_id, service_id), mut accumulator)| {
                accumulator
                    .members
                    .sort_by(|left, right| left.resource.cmp(&right.resource));
                let mut provenance = accumulator
                    .provenance
                    .iter()
                    .map(|(_, provenance)| provenance.clone())
                    .collect::<Vec<_>>();
                provenance.sort_by(|left, right| left.sort_key().cmp(&right.sort_key()));
                provenance.dedup();
                let mut member_provenance = accumulator.provenance;
                member_provenance.sort_by(|left, right| {
                    left.0
                        .cmp(&right.0)
                        .then_with(|| left.1.sort_key().cmp(&right.1.sort_key()))
                });
                let inner_member_provenance = member_provenance
                    .into_iter()
                    .fold(Vec::new(), |mut grouped, (resource, item_provenance)| {
                        extend_member_provenance(&mut grouped, resource, item_provenance);
                        grouped
                    })
                    .into_iter()
                    .map(|(resource, evidence)| (resource, evidence.into_boxed_slice()))
                    .collect::<Vec<_>>();
                ApplicationGroup {
                    application_id,
                    environment_id,
                    service_id,
                    members: accumulator.members.into_boxed_slice(),
                    provenance: provenance.into_boxed_slice(),
                    member_provenance: inner_member_provenance.into_boxed_slice(),
                }
            },
        )
        .collect()
}

fn extend_member_provenance(
    grouped: &mut Vec<(ResourceKey, Vec<ApplicationProvenance>)>,
    resource: ResourceKey,
    item_provenance: ApplicationProvenance,
) {
    if let Some((last_resource, evidence)) = grouped.last_mut()
        && last_resource == &resource
    {
        if evidence.last() != Some(&item_provenance) {
            evidence.push(item_provenance);
        }
        return;
    }
    grouped.push((resource, vec![item_provenance]));
}

fn normalize_unknown(unknown: &mut Vec<ResourceKey>) {
    unknown.sort();
    unknown.dedup();
}

fn normalize_evidence_gaps(evidence_gaps: &mut Vec<ApplicationEvidenceGap>) {
    evidence_gaps.sort_by(|left, right| {
        (&left.resource, left.source, left.coverage).cmp(&(
            &right.resource,
            right.source,
            right.coverage,
        ))
    });
    evidence_gaps.dedup();
}
