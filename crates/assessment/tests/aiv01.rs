#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::maps::graph::{
    CanonicalGraph, GraphError, GraphPublication, MAX_GRAPH_EDGES, MAX_GRAPH_EVIDENCE,
    MAX_GRAPH_NODES, SnapshotCoverage, SnapshotEvidence,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope, Resolution,
};
use inventory_assessment::snapshot::s06::RecordOutcome;
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, ResourceKey};
use sha2::Digest;

#[path = "aiv01/acceptance.rs"]
mod acceptance;
#[path = "aiv10.rs"]
mod aiv10;
#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "aiv01/canonicalization.rs"]
mod canonicalization;
#[path = "aiv01/edge_order_adversarial.rs"]
mod edge_order_adversarial;
#[path = "aiv01/edges.rs"]
mod edges;
#[path = "aiv01/evidence.rs"]
mod evidence;
#[path = "aiv01/identity.rs"]
mod identity;
#[path = "aiv01/limits.rs"]
mod limits;
#[path = "aiv01/ordering.rs"]
mod ordering;
#[path = "../test_support/reference_records.rs"]
mod reference_records;

fn key(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::instance_key(id)
}

fn key_with(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::key_with(account, region, kind, id)
}

fn endpoint(id: &str) -> Result<Endpoint<'_>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::instance_endpoint(id)
}

fn reference(id: &str) -> Result<Reference<'_>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::reference_with("123456789012", "us-east-1", "aws::ec2::instance", id)
}

fn reference_with<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    mode: RelationTargetMode,
    path: &[u32],
    value: &'a str,
    candidate_kinds: &[&'a str],
) -> Result<Reference<'a>, inventory_assessment::snapshot::s05::CodecError> {
    Reference::new(
        &ReferenceScope::new(account, region, kind),
        mode,
        path,
        value,
        candidate_kinds,
    )
}

fn observed_edge<'a>(
    from: Endpoint<'a>,
    to: Endpoint<'a>,
    relation: &'a str,
    evidence: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new(relation, EdgeSource::ReviewedRule),
        reference(to.id())?,
        to,
        evidence,
    )
}

fn unresolved_edge<'a>(
    from: Endpoint<'a>,
    target_id: &'a str,
    relation: &'a str,
    evidence: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    ReferenceOutcome::unresolved(
        from,
        &ReferenceRelation::new(relation, EdgeSource::Model),
        reference(target_id)?,
        evidence,
    )
}

fn finding() -> Result<Finding, inventory_assessment::evidence::fact::FactError> {
    finding_for(b"r1", 0)
}

fn finding_at(period: u64) -> Result<Finding, inventory_assessment::evidence::fact::FactError> {
    finding_for(b"r1", period)
}

fn finding_for(
    subject: &[u8],
    period: u64,
) -> Result<Finding, inventory_assessment::evidence::fact::FactError> {
    finding_with_fields(
        subject,
        b"snapshot",
        period,
        CoverageClass::Fresh,
        ReasonCode::None,
        AmountBasis::KnownZero,
    )
}

fn finding_with(
    period: u64,
    coverage: CoverageClass,
    reason: ReasonCode,
    basis: AmountBasis,
) -> Result<Finding, inventory_assessment::evidence::fact::FactError> {
    finding_with_fields(b"r1", b"snapshot", period, coverage, reason, basis)
}

fn finding_with_subject_and_envelope(
    subject: &[u8],
    period: u64,
    coverage: CoverageClass,
    reason: ReasonCode,
    basis: AmountBasis,
) -> Result<Finding, inventory_assessment::evidence::fact::FactError> {
    finding_with_fields(subject, b"snapshot", period, coverage, reason, basis)
}

fn finding_with_fields(
    subject: &[u8],
    source: &[u8],
    period: u64,
    coverage: CoverageClass,
    reason: ReasonCode,
    basis: AmountBasis,
) -> Result<Finding, inventory_assessment::evidence::fact::FactError> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: coverage,
        reason_code: reason,
        observed_at_ms: period.saturating_add(1),
        confidence_permille: 1000,
        amount_basis: basis,
    })?;
    let reference = EvidenceReference::from_bytes(sha2::Sha256::digest(source).into());
    Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: b"map.graph",
        rule_version: b"v1",
        subject_key: subject,
        evidence_source: source,
        evidence_reference: reference,
        period,
        envelope,
    })
}

fn nodes(count: usize) -> Result<Vec<ResourceKey>, inventory_core::inventory::InventoryError> {
    (0..count).map(|index| key(&format!("r-{index}"))).collect()
}

fn repeated_edges(
    count: usize,
) -> Result<Vec<ReferenceOutcome<'static>>, inventory_assessment::snapshot::s05::CodecError> {
    let edge = observed_edge(endpoint("r-1")?, endpoint("r-2")?, "attaches", &["e1"])?;
    Ok(vec![edge; count])
}

fn graph_input<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
    evidence: &'a [Finding],
) -> SnapshotEvidence<'a> {
    SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes,
        edges,
        evidence,
    }
}

#[test]
fn equal_resource_ids_across_account_region_and_kind_project_stably()
-> Result<(), Box<dyn std::error::Error>> {
    let base = key_with("111111111111", "us-east-1", "aws::ec2::instance", "shared")?;
    let account_variant = key_with("222222222222", "us-east-1", "aws::ec2::instance", "shared")?;
    let region_variant = key_with("111111111111", "us-west-2", "aws::ec2::instance", "shared")?;
    let kind_variant = key_with("111111111111", "us-east-1", "aws::s3::bucket", "shared")?;
    let first_nodes = [
        region_variant.clone(),
        account_variant.clone(),
        kind_variant.clone(),
        base.clone(),
    ];
    let repeated_nodes = [
        account_variant.clone(),
        base.clone(),
        region_variant.clone(),
        kind_variant.clone(),
    ];
    let expected_nodes = [
        key_with("111111111111", "us-east-1", "aws::ec2::instance", "shared")?,
        key_with("111111111111", "us-east-1", "aws::s3::bucket", "shared")?,
        key_with("111111111111", "us-west-2", "aws::ec2::instance", "shared")?,
        key_with("222222222222", "us-east-1", "aws::ec2::instance", "shared")?,
    ];

    let from_base = Endpoint::new("111111111111", "us-east-1", "aws::ec2::instance", "shared")?;
    let from_account = Endpoint::new("222222222222", "us-east-1", "aws::ec2::instance", "shared")?;
    let from_region = Endpoint::new("111111111111", "us-west-2", "aws::ec2::instance", "shared")?;
    let from_kind = Endpoint::new("111111111111", "us-east-1", "aws::s3::bucket", "shared")?;
    let base_to_account = ReferenceOutcome::resolved(
        from_base,
        &ReferenceRelation::new("account-link", EdgeSource::ReviewedRule),
        reference_with(
            "222222222222",
            "us-east-1",
            "aws::ec2::instance",
            RelationTargetMode::CanonicalId,
            &[],
            "shared",
            &["aws::ec2::instance"],
        )?,
        from_account,
        &["edge-account"],
    )?;
    let kind_to_region = ReferenceOutcome::resolved(
        from_kind,
        &ReferenceRelation::new("kind-link", EdgeSource::ReviewedRule),
        reference_with(
            "111111111111",
            "us-west-2",
            "aws::ec2::instance",
            RelationTargetMode::CanonicalId,
            &[],
            "shared",
            &["aws::ec2::instance"],
        )?,
        from_region,
        &["edge-region"],
    )?;
    let region_to_base = ReferenceOutcome::resolved(
        from_region,
        &ReferenceRelation::new("region-link", EdgeSource::ReviewedRule),
        reference_with(
            "111111111111",
            "us-east-1",
            "aws::ec2::instance",
            RelationTargetMode::CanonicalId,
            &[],
            "shared",
            &["aws::ec2::instance"],
        )?,
        from_base,
        &["edge-base"],
    )?;
    let account_to_missing = ReferenceOutcome::unresolved(
        from_account,
        &ReferenceRelation::new("unresolved-link", EdgeSource::Model),
        reference_with(
            "333333333333",
            "ap-southeast-2",
            "aws::lambda::function",
            RelationTargetMode::CanonicalId,
            &[],
            "missing",
            &["aws::lambda::function"],
        )?,
        &["edge-missing"],
    )?;
    let first_edges = [
        region_to_base.clone(),
        account_to_missing.clone(),
        base_to_account.clone(),
        kind_to_region.clone(),
    ];
    let repeated_edges = [
        kind_to_region.clone(),
        base_to_account.clone(),
        account_to_missing.clone(),
        region_to_base.clone(),
    ];
    let evidence = [finding_for(b"shared-id-evidence", 31)?];

    let graph = CanonicalGraph::from_snapshot(&graph_input(&first_nodes, &first_edges, &evidence))?;
    let repeated_graph =
        CanonicalGraph::from_snapshot(&graph_input(&repeated_nodes, &repeated_edges, &evidence))?;

    assert_eq!(graph.coverage(), SnapshotCoverage::Complete);
    assert_eq!(
        graph.nodes(),
        &[
            &expected_nodes[0],
            &expected_nodes[1],
            &expected_nodes[2],
            &expected_nodes[3],
        ]
    );
    assert_eq!(repeated_graph.nodes(), graph.nodes());
    assert_eq!(graph.edges().len(), 4);
    assert_eq!(
        [
            graph.edges()[0].relation(),
            graph.edges()[1].relation(),
            graph.edges()[2].relation(),
            graph.edges()[3].relation(),
        ],
        [
            "account-link",
            "kind-link",
            "region-link",
            "unresolved-link"
        ]
    );
    assert_eq!(graph.edges()[0], &base_to_account);
    assert_eq!(
        graph.edges()[0].from(),
        Endpoint::new("111111111111", "us-east-1", "aws::ec2::instance", "shared")?
    );
    assert_eq!(
        graph.edges()[0].claimed_resolution(),
        &Resolution::Resolved(Endpoint::new(
            "222222222222",
            "us-east-1",
            "aws::ec2::instance",
            "shared",
        )?)
    );
    assert_eq!(graph.edges()[0].target().account(), "222222222222");
    assert_eq!(graph.edges()[0].target().region(), "us-east-1");
    assert_eq!(graph.edges()[0].target().kind(), "aws::ec2::instance");
    assert_eq!(graph.edges()[0].target().value(), "shared");
    assert_eq!(graph.edges()[1], &kind_to_region);
    assert_eq!(
        graph.edges()[1].from(),
        Endpoint::new("111111111111", "us-east-1", "aws::s3::bucket", "shared")?
    );
    assert_eq!(
        graph.edges()[1].claimed_resolution(),
        &Resolution::Resolved(Endpoint::new(
            "111111111111",
            "us-west-2",
            "aws::ec2::instance",
            "shared",
        )?)
    );
    assert_eq!(graph.edges()[1].target().account(), "111111111111");
    assert_eq!(graph.edges()[1].target().region(), "us-west-2");
    assert_eq!(graph.edges()[1].target().kind(), "aws::ec2::instance");
    assert_eq!(graph.edges()[1].target().value(), "shared");
    assert_eq!(graph.edges()[2], &region_to_base);
    assert_eq!(
        graph.edges()[2].from(),
        Endpoint::new("111111111111", "us-west-2", "aws::ec2::instance", "shared")?
    );
    assert_eq!(
        graph.edges()[2].claimed_resolution(),
        &Resolution::Resolved(Endpoint::new(
            "111111111111",
            "us-east-1",
            "aws::ec2::instance",
            "shared",
        )?)
    );
    assert_eq!(graph.edges()[2].target().account(), "111111111111");
    assert_eq!(graph.edges()[2].target().region(), "us-east-1");
    assert_eq!(graph.edges()[2].target().kind(), "aws::ec2::instance");
    assert_eq!(graph.edges()[2].target().value(), "shared");
    assert_eq!(graph.edges()[3], &account_to_missing);
    assert_eq!(
        graph.edges()[3].from(),
        Endpoint::new("222222222222", "us-east-1", "aws::ec2::instance", "shared")?
    );
    assert_eq!(
        graph.edges()[3].claimed_resolution(),
        &Resolution::Unresolved
    );
    assert_eq!(graph.edges()[3].target().account(), "333333333333");
    assert_eq!(graph.edges()[3].target().region(), "ap-southeast-2");
    assert_eq!(graph.edges()[3].target().kind(), "aws::lambda::function");
    assert_eq!(graph.edges()[3].target().value(), "missing");
    assert_eq!(graph.evidence().len(), 1);
    assert_eq!(graph.evidence()[0].stable_id(), evidence[0].stable_id());
    assert_eq!(graph.evidence()[0].period(), 31);
    assert_eq!(repeated_graph.edges(), graph.edges());
    assert_eq!(repeated_graph.evidence(), graph.evidence());
    Ok(())
}
