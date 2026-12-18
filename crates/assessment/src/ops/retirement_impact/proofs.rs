use super::{
    RelationshipEndpoint, RelationshipUncertainty, RetirementImpactStatus,
    ServiceRelationKind, resolve_retirement_impact,
};
use crate::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use crate::ops::service_retirement::{
    FeatureVersion, RetirementNoticeRecord, ServiceName, parse_retirement_notice,
};
use crate::snapshot::s05::{Endpoint, Reference, ReferenceOutcome};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{
    AccountId, EdgeSource, Kind, Relation, ResourceId, ResourceKey, ScopeOutcome,
};

fn resource_key(id: &str) -> ResourceKey {
    ResourceKey {
        account: match AccountId::parse("123456789012") {
            Ok(value) => value,
            Err(_) => kani::assert(false, "bounded account fixture must be valid"),
        },
        region: match inventory_core::inventory::Region::parse("us-east-1") {
            Ok(value) => value,
            Err(_) => kani::assert(false, "bounded region fixture must be valid"),
        },
        kind: match Kind::parse("AWS::Test::Database") {
            Ok(value) => value,
            Err(_) => kani::assert(false, "bounded resource kind fixture must be valid"),
        },
        id: match ResourceId::parse(id) {
            Ok(value) => value,
            Err(_) => kani::assert(false, "bounded resource ID fixture must be valid"),
        },
    }
}

fn notice() -> crate::ops::service_retirement::RetirementNotice {
    match parse_retirement_notice(&RetirementNoticeRecord {
        notice_id: "retirement-1",
        service: "test-service",
        feature_version: "test-v1",
        resource: Some("db1"),
        effective: Some("2031-04-05"),
    }) {
        Ok(value) => value,
        Err(_) => kani::assert(false, "bounded notice fixture must be valid"),
    }
}

fn endpoint(id: &str) -> Endpoint<'_> {
    match Endpoint::new("123456789012", "us-east-1", "AWS::Test::Database", id) {
        Ok(value) => value,
        Err(_) => kani::assert(false, "bounded endpoint fixture must be valid"),
    }
}

fn mapping<'a>(
    service: &'a ServiceName,
    version: &'a FeatureVersion,
    relation: &'a Relation,
    kind: &'a Kind,
) -> ServiceRelationKind<'a> {
    ServiceRelationKind {
        service,
        feature_version: version,
        relation,
        endpoint: RelationshipEndpoint::To,
        kind,
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn public_indexed_impact_preserves_selected_identity() {
    let source = resource_key("parent");
    let selected = resource_key("db1");
    let source_endpoint = endpoint("parent");
    let selected_endpoint = endpoint("db1");
    let reference = match Reference::new(
        "123456789012",
        "us-east-1",
        "AWS::Test::Database",
        RelationTargetMode::CanonicalId,
        &[],
        "db1",
        &["AWS::Test::Database"],
    ) {
        Ok(value) => value,
        Err(_) => kani::assert(false, "bounded reference fixture must be valid"),
    };
    let outcome = match ReferenceOutcome::resolved(
        source_endpoint,
        "uses",
        EdgeSource::ReviewedRule,
        reference,
        selected_endpoint,
        &["evidence-a"],
    ) {
        Ok(value) => value,
        Err(_) => kani::assert(false, "bounded relationship fixture must be valid"),
    };
    let outcomes = [outcome];
    let nodes = [source, selected];
    let findings = [];
    let graph = match CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &outcomes,
        evidence: &findings,
    }) {
        Ok(value) => value,
        Err(_) => kani::assert(false, "bounded graph fixture must be valid"),
    };
    let service = ServiceName("test-service".to_owned());
    let version = FeatureVersion("test-v1".to_owned());
    let relation = match Relation::parse("uses") {
        Ok(value) => value,
        Err(_) => kani::assert(false, "bounded relation fixture must be valid"),
    };
    let kind = match Kind::parse("AWS::Test::Database") {
        Ok(value) => value,
        Err(_) => kani::assert(false, "bounded kind fixture must be valid"),
    };
    let mappings = [mapping(&service, &version, &relation, &kind)];
    let report = match resolve_retirement_impact(&notice(), &mappings, &graph, &[]) {
        Ok(value) => value,
        Err(_) => kani::assert(false, "bounded graph assessment must succeed"),
    };
    assert_eq!(report.status, RetirementImpactStatus::Impacted);
    assert_eq!(report.impacts.len(), 1);
    assert_eq!(report.impacts[0].endpoint, selected_endpoint);
    assert_eq!(report.snapshot_coverage, SnapshotCoverage::Complete);
    assert!(!report.absence_asserted);
}

#[kani::proof]
#[kani::unwind(8)]
fn exact_selector_does_not_clear_partial_or_neighbor_scope() {
    let adjacent = resource_key("db10");
    let nodes = [adjacent];
    let edges = [];
    let findings = [];
    let graph = match CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &findings,
    }) {
        Ok(value) => value,
        Err(_) => kani::assert(false, "bounded graph fixture must be valid"),
    };
    let service = ServiceName("test-service".to_owned());
    let version = FeatureVersion("test-v1".to_owned());
    let relation = match Relation::parse("uses") {
        Ok(value) => value,
        Err(_) => kani::assert(false, "bounded relation fixture must be valid"),
    };
    let kind = match Kind::parse("AWS::Test::Database") {
        Ok(value) => value,
        Err(_) => kani::assert(false, "bounded kind fixture must be valid"),
    };
    let mappings = [mapping(&service, &version, &relation, &kind)];
    let report = match resolve_retirement_impact(&notice(), &mappings, &graph, &[]) {
        Ok(value) => value,
        Err(_) => kani::assert(false, "bounded graph assessment must succeed"),
    };
    assert_eq!(report.status, RetirementImpactStatus::Incomplete);
    assert!(report.impacts.is_empty());
    assert!(!report.absence_asserted);
    let _ = ScopeOutcome::Complete;
    let _ = RelationshipUncertainty::Unresolved;
}
