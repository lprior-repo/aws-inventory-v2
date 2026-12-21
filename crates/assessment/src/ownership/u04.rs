//! Repository attribution normalized from provenance-backed application groups.

#[cfg_attr(inventory_verus, verus_verify)]
mod decision;
#[cfg(test)]
#[path = "u04/decision_tests.rs"]
mod decision_tests;
#[cfg(kani)]
mod proofs;
use super::app::{ApplicationGroupingOutcome, ApplicationProvenance};
use inventory_core::inventory::ResourceKey;

/// Normalized repository ownership. A group can only reach this boundary after
/// the application grouping engine has checked catalog, mapping, or stack evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepositoryOwnership<'a> {
    Assigned {
        application_id: &'a str,
        provenance: &'a ApplicationProvenance,
        /// Lower-priority evidence retained without replacing verified provenance.
        lower_tag: Option<&'a str>,
    },
    Unknown {
        tag: Option<&'a str>,
        author: Option<&'a str>,
    },
}

/// Project the real application-grouping result for one resource. Verified
/// mapping precedes stack; catalog, tag, and author remain
/// contextual evidence only and never create successful membership.
pub fn resolve_repository_ownership<'a>(
    grouping: &'a ApplicationGroupingOutcome,
    resource: &ResourceKey,
    tag_application: Option<&'a str>,
    author: Option<&'a str>,
) -> RepositoryOwnership<'a> {
    let group = grouping
        .groups()
        .iter()
        .find(|group| group.contains_resource(resource));
    let Some(group) = group else {
        return RepositoryOwnership::Unknown {
            tag: tag_application,
            author,
        };
    };
    let evidence = group.provenance_for(resource);
    let mapping = evidence.iter().find(|item| match item {
        ApplicationProvenance::ApprovedTagMapping {
            mapping_id,
            source_ref,
        } => decision::trusted_mapping(
            !mapping_id.as_str().is_empty()
                && !source_ref.as_str().is_empty()
                && source_ref.as_str().len() <= super::app::MAX_SOURCE_REF_BYTES,
            true,
            true,
        ),
        _ => false,
    });
    let stack = evidence.iter().find(|item| {
        matches!(
            item,
            ApplicationProvenance::StackRelation { source_ref, .. }
                if !source_ref.as_str().is_empty()
                    && source_ref.as_str().len() <= super::app::MAX_SOURCE_REF_BYTES
        )
    });
    let provenance = mapping.or(stack);
    let Some(provenance) = provenance else {
        return RepositoryOwnership::Unknown {
            tag: tag_application,
            author,
        };
    };
    let class = decision::evidence_class(
        mapping.is_some(),
        matches!(provenance, ApplicationProvenance::StackRelation { .. }),
        tag_application.is_some(),
        author.is_some(),
    );
    if !decision::assignment_admitted(class) {
        return RepositoryOwnership::Unknown {
            tag: tag_application,
            author,
        };
    }
    RepositoryOwnership::Assigned {
        application_id: group.application_id().as_str(),
        provenance,
        lower_tag: tag_application,
    }
}
