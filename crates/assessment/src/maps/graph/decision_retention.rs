use super::super::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EnvelopeInput, EvidenceContext,
    EvidenceReference, Finding, FindingInput, ReasonCode,
};
use crate::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope, Resolution,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{AccountId, EdgeSource, Kind, Region, ResourceId, ResourceKey};

fn key(id: &str) -> Option<ResourceKey> {
    Some(ResourceKey {
        account: AccountId::parse("123456789012").ok()?,
        region: Region::parse("us-east-1").ok()?,
        kind: Kind::parse("aws::ec2::instance").ok()?,
        id: ResourceId::parse(id).ok()?,
    })
}

fn endpoint(id: &str) -> Option<Endpoint<'_>> {
    Endpoint::new("123456789012", "us-east-1", "aws::ec2::instance", id).ok()
}

fn relationship(resolved: bool) -> Option<ReferenceOutcome<'static>> {
    let target = Reference::new(
        &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::instance"),
        RelationTargetMode::CanonicalId,
        &[],
        "r2",
        &["aws::ec2::instance"],
    )
    .ok()?;
    let from = endpoint("r1")?;
    let keys = ["opaque-a", "opaque-b"];
    if resolved {
        ReferenceOutcome::resolved(
            from,
            &ReferenceRelation::new("links", EdgeSource::Model),
            target,
            endpoint("r2")?,
            &keys,
        )
        .ok()
    } else {
        ReferenceOutcome::unresolved(
            from,
            &ReferenceRelation::new("links", EdgeSource::Model),
            target,
            &keys,
        )
        .ok()
    }
}

fn findings() -> Option<[Finding; 2]> {
    let partial = Envelope::new(&EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012").ok()?,
        coverage_class: CoverageClass::Partial,
        reason_code: ReasonCode::PartialCoverage,
        observed_at_ms: 100,
        confidence_permille: 700,
        amount_basis: AmountBasis::Incremental { usd_micros: 125 },
    })
    .ok()?;
    let absent = Envelope::new(&EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012").ok()?,
        coverage_class: CoverageClass::NoCoverage,
        reason_code: ReasonCode::FieldAbsent,
        observed_at_ms: 200,
        confidence_permille: 0,
        amount_basis: AmountBasis::Absent,
    })
    .ok()?;
    Some([
        Finding::new(&FindingInput {
            rule_id: b"rule",
            rule_version: b"v1",
            subject_key: b"subject",
            evidence_source: b"src",
            evidence_reference: EvidenceReference::from_bytes([1; 32]),
            period: 7,
            envelope: partial,
        })
        .ok()?,
        Finding::new(&FindingInput {
            rule_id: b"rule",
            rule_version: b"v1",
            subject_key: b"subject",
            evidence_source: b"src",
            evidence_reference: EvidenceReference::from_bytes([2; 32]),
            period: 8,
            envelope: absent,
        })
        .ok()?,
    ])
}

fn assert_edges(
    actual: &[&ReferenceOutcome<'_>],
    first: &ReferenceOutcome<'_>,
    second: &ReferenceOutcome<'_>,
    unresolved: &ReferenceOutcome<'_>,
) {
    let [a, b, c] = actual else {
        kani::assert(
            false,
            "both resolved rows and the unresolved row are retained",
        );
        return;
    };
    assert!(std::ptr::eq(*c, unresolved));
    assert!(
        (std::ptr::eq(*a, first) && std::ptr::eq(*b, second))
            || (std::ptr::eq(*a, second) && std::ptr::eq(*b, first))
    );
    for resolved in [a, b] {
        assert!(matches!(resolved.resolution(), Resolution::Resolved(to) if to.id() == "r2"));
        assert_eq!(resolved.evidence_keys(), &["opaque-a", "opaque-b"]);
    }
    assert!(matches!(c.resolution(), Resolution::Unresolved));
    assert_eq!(c.target().value(), "r2");
    assert_eq!(c.evidence_keys(), &["opaque-a", "opaque-b"]);
}

fn assert_evidence(actual: &[&Finding], partial: &Finding, absent: &Finding) {
    let [first, second] = actual else {
        kani::assert(false, "both observation periods are retained");
        return;
    };
    assert!(std::ptr::eq(*first, partial));
    assert!(std::ptr::eq(*second, absent));
    assert_eq!(first.period(), 7);
    assert_eq!(second.period(), 8);
    assert_eq!(first.envelope().coverage_class(), CoverageClass::Partial);
    assert_eq!(
        first.envelope().amount_basis(),
        AmountBasis::Incremental { usd_micros: 125 }
    );
    assert!(second.envelope().estimate_is_absent());
    assert!(!second.envelope().estimate_is_known_zero());
}

#[kani::proof]
#[kani::unwind(65)]
fn projection_retains_each_borrowed_row_in_both_input_orders() {
    let (Some(r2), Some(r1), Some(a), Some(b), Some(c), Some([partial, absent])) = (
        key("r2"),
        key("r1"),
        relationship(true),
        relationship(true),
        relationship(false),
        findings(),
    ) else {
        kani::assert(false, "retention fixture has valid typed inputs");
        return;
    };
    let reversed: bool = kani::any();
    let nodes = if reversed { [r1, r2] } else { [r2, r1] };
    let edges = if reversed { [a, b, c] } else { [c, b, a] };
    let evidence = if reversed {
        [partial, absent]
    } else {
        [absent, partial]
    };
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &evidence,
    };
    let Ok(graph) = CanonicalGraph::from_snapshot(&input) else {
        kani::assert(false, "mixed partial snapshot projects successfully");
        return;
    };
    assert_eq!(graph.coverage(), SnapshotCoverage::Partial);
    let [before, after] = &nodes;
    let [first, second] = graph.nodes() else {
        kani::assert(false, "both node rows are retained");
        return;
    };
    let [edge_first, edge_middle, edge_last] = &edges;
    let [fact_first, fact_last] = &evidence;
    if reversed {
        assert!(std::ptr::eq(*first, before) && std::ptr::eq(*second, after));
        assert_edges(graph.edges(), edge_first, edge_middle, edge_last);
        assert_evidence(graph.evidence(), fact_first, fact_last);
    } else {
        assert!(std::ptr::eq(*first, after) && std::ptr::eq(*second, before));
        assert_edges(graph.edges(), edge_middle, edge_last, edge_first);
        assert_evidence(graph.evidence(), fact_last, fact_first);
    }
    kani::cover!(
        reversed,
        "canonical input retains both resolved rows and opaque keys"
    );
    kani::cover!(
        !reversed,
        "reverse input retains both resolved rows and opaque keys"
    );
}
