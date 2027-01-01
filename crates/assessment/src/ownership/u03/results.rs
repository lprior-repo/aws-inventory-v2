use super::{
    InheritanceCandidate, InheritanceHop, InheritanceUnknownReason, Relation, TagSource,
    UnknownEvidence, UnknownEvidenceKind, UnknownReason, WalkResult, traversal,
};

pub(super) fn canonicalize(result: &mut WalkResult) {
    result.candidates.sort_by(candidate_order);
    result.evidence.sort_by(evidence_order);
    result.evidence.dedup();
    result.unsupported_relations.sort();
    result.unsupported_relations.dedup();
    result.visited.sort();
    result.visited.dedup();
}

pub(super) fn candidate_order(
    left: &InheritanceCandidate,
    right: &InheritanceCandidate,
) -> std::cmp::Ordering {
    left.priority
        .cmp(&right.priority)
        .then_with(|| left.owner.cmp(&right.owner))
        .then_with(|| left.source_ref.cmp(&right.source_ref))
        .then_with(|| hop_order(&left.hops, &right.hops))
}

fn hop_order(left: &[InheritanceHop], right: &[InheritanceHop]) -> std::cmp::Ordering {
    left.iter()
        .map(|hop| {
            (
                &hop.from,
                &hop.to,
                traversal::allowed_relation_key(hop.relation),
            )
        })
        .cmp(right.iter().map(|hop| {
            (
                &hop.from,
                &hop.to,
                traversal::allowed_relation_key(hop.relation),
            )
        }))
}

fn evidence_order(left: &UnknownEvidence, right: &UnknownEvidence) -> std::cmp::Ordering {
    left.resource
        .cmp(&right.resource)
        .then_with(|| match (&left.kind, &right.kind) {
            (
                UnknownEvidenceKind::Direct {
                    reason: left_reason,
                    coverage: left_coverage,
                    source: left_source,
                },
                UnknownEvidenceKind::Direct {
                    reason: right_reason,
                    coverage: right_coverage,
                    source: right_source,
                },
            ) => direct_reason_key(*left_reason)
                .cmp(direct_reason_key(*right_reason))
                .then_with(|| left_coverage.as_str().cmp(right_coverage.as_str()))
                .then_with(|| {
                    left_source
                        .map_or("", TagSource::as_str)
                        .cmp(right_source.map_or("", TagSource::as_str))
                }),
            (UnknownEvidenceKind::Direct { .. }, UnknownEvidenceKind::Relation { .. }) => {
                std::cmp::Ordering::Less
            }
            (UnknownEvidenceKind::Relation { .. }, UnknownEvidenceKind::Direct { .. }) => {
                std::cmp::Ordering::Greater
            }
            (
                UnknownEvidenceKind::Relation {
                    reason: left_reason,
                    relation: left_relation,
                    coverage: left_coverage,
                },
                UnknownEvidenceKind::Relation {
                    reason: right_reason,
                    relation: right_relation,
                    coverage: right_coverage,
                },
            ) => inheritance_reason_key(*left_reason)
                .cmp(inheritance_reason_key(*right_reason))
                .then_with(|| left_coverage.as_str().cmp(right_coverage.as_str()))
                .then_with(|| {
                    left_relation
                        .as_ref()
                        .map_or("", Relation::as_str)
                        .cmp(right_relation.as_ref().map_or("", Relation::as_str))
                }),
        })
}

fn direct_reason_key(reason: UnknownReason) -> &'static str {
    match reason {
        UnknownReason::TagReadFailed => "tag-read-failed",
        UnknownReason::TagReadPartial => "tag-read-partial",
        UnknownReason::TagReadUnobserved => "tag-read-unobserved",
        UnknownReason::MissingResourceObservation => "missing-resource-observation",
    }
}

fn inheritance_reason_key(reason: InheritanceUnknownReason) -> &'static str {
    match reason {
        InheritanceUnknownReason::Direct(value) => direct_reason_key(value),
        InheritanceUnknownReason::IncompleteRelationEvidence => "incomplete-relation-evidence",
        InheritanceUnknownReason::UnsupportedRelation => "unsupported-relation",
        InheritanceUnknownReason::RelationNotAllowed => "relation-not-allowed",
        InheritanceUnknownReason::ApplicationMembershipUnresolved => {
            "application-membership-unresolved"
        }
        InheritanceUnknownReason::MissingServiceOwnerFact => "missing-service-owner-fact",
        InheritanceUnknownReason::HopLimitReached => "hop-limit-reached",
    }
}
