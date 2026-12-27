use crate::maps::graph::endpoint_matches_key;
use crate::snapshot::s05::{ReferenceOutcome, Resolution};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::ResourceKey;

pub(crate) fn target_may_match(outcome: &ReferenceOutcome<'_>, key: &ResourceKey) -> bool {
    match outcome.claimed_resolution() {
        Resolution::Resolved(endpoint) => endpoint_matches_key(*endpoint, key),
        Resolution::Ambiguous(candidates) => candidates
            .iter()
            .any(|endpoint| endpoint_matches_key(*endpoint, key)),
        Resolution::Unresolved => {
            let target = outcome.target();
            if target.account() != key.account.as_str()
                || target.region() != key.region.as_str()
                || !target.candidate_kinds().contains(&key.kind.as_str())
            {
                return false;
            }
            target.mode() != RelationTargetMode::CanonicalId || target.value() == key.id.as_str()
        }
    }
}
