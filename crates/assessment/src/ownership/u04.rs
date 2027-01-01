#[cfg_attr(inventory_verus, verus_verify)]
mod decision;
#[cfg(test)]
#[path = "u04/decision_tests.rs"]
mod decision_tests;
#[cfg(kani)]
mod proofs;
use super::app::{ApplicationGroupingOutcome, ApplicationProvenance};
use inventory_core::inventory::ResourceKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepositoryOwnership<'a> {
    Assigned {
        application_id: &'a str,
        provenance: &'a ApplicationProvenance,
        lower_tag: Option<&'a str>,
    },
    Unknown {
        tag: Option<&'a str>,
        author: Option<&'a str>,
    },
}

#[must_use]
pub fn resolve_repository_ownership<'a>(
    grouping: &'a ApplicationGroupingOutcome,
    resource: &ResourceKey,
    tag_application: Option<&'a str>,
    author: Option<&'a str>,
) -> RepositoryOwnership<'a> {
    let group = grouping.group_for(resource);
    let evidence = group.map_or(&[][..], |inner_group| inner_group.provenance_for(resource));
    let mapping = evidence.iter().find(|item| match item {
        ApplicationProvenance::ApprovedTagMapping {
            mapping_id,
            source_ref,
        } => {
            !mapping_id.is_empty()
                && !source_ref.as_str().is_empty()
                && source_ref.as_str().len() <= super::app::MAX_SOURCE_REF_BYTES
        }
        ApplicationProvenance::DeclaredServiceCatalog { .. }
        | ApplicationProvenance::StackRelation { .. } => false,
    });
    let stack = evidence.iter().find(|item| {
        matches!(
            item,
            ApplicationProvenance::StackRelation {
                stack_id,
                source_ref,
                ..
            } if !stack_id.is_empty()
                && stack_id.len() <= super::app::MAX_SOURCE_REF_BYTES
                && !source_ref.as_str().is_empty()
                && source_ref.as_str().len() <= super::app::MAX_SOURCE_REF_BYTES
        )
    });
    let class = decision::evidence_class(
        mapping.is_some(),
        stack.is_some(),
        tag_application.is_some(),
        author.is_some(),
    );
    let admitted = decision::assignment_admitted(class);
    let provenance = if admitted { mapping.or(stack) } else { None };
    match (group, provenance) {
        (Some(present_group), Some(present_provenance)) => RepositoryOwnership::Assigned {
            application_id: present_group.application_id().as_str(),
            provenance: present_provenance,
            lower_tag: tag_application,
        },
        _ => RepositoryOwnership::Unknown {
            tag: tag_application,
            author,
        },
    }
}
