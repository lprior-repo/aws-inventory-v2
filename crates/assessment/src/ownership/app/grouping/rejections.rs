use super::super::{
    ApplicationCandidateRef, ApplicationMembershipInput, ApplicationProvenance,
    ApplicationRejection,
};
use super::Candidate;

pub(super) fn candidate_conflict_at_rank(
    input: &ApplicationMembershipInput,
    candidates: &[Candidate],
    rank: u8,
) -> ApplicationRejection {
    let mut references = candidates
        .iter()
        .take_while(|candidate| candidate.rank == rank)
        .map(Candidate::reference)
        .collect::<Vec<_>>();
    append_catalog_conflict_refs(input, &mut references, candidates);
    references.sort();
    references.dedup();
    ApplicationRejection::ConflictingMembershipCandidates {
        resource: input.resource.clone(),
        candidates: references.into_boxed_slice(),
    }
}

fn append_catalog_conflict_refs(
    input: &ApplicationMembershipInput,
    references: &mut Vec<ApplicationCandidateRef>,
    candidates: &[Candidate],
) {
    for candidate in candidates {
        if candidate.strategy != crate::ownership::u01::OwnershipStrategy::Application {
            continue;
        }
        for entry in input.catalog_entries.iter().filter(|entry| {
            entry.application_id == candidate.application_id
                && entry.environment_id == candidate.environment_id
                && entry.service_id == candidate.service_id
        }) {
            references.push(ApplicationCandidateRef {
                application_id: entry.application_id.clone(),
                environment_id: entry.environment_id.clone(),
                service_id: entry.service_id.clone(),
                provenance: ApplicationProvenance::DeclaredServiceCatalog {
                    catalog_id: entry.catalog_id.clone(),
                    service_id: entry.service_id.as_str().to_owned(),
                    source_ref: entry.source_ref.clone(),
                },
            });
        }
    }
}

pub(super) fn candidate_conflict(
    input: &ApplicationMembershipInput,
    candidates: &[Candidate],
) -> ApplicationRejection {
    let mut references: Vec<ApplicationCandidateRef> = candidates
        .iter()
        .map(Candidate::reference)
        .collect();
    references.sort();
    references.dedup();
    ApplicationRejection::ConflictingMembershipCandidates {
        resource: input.resource.clone(),
        candidates: references.into_boxed_slice(),
    }
}


