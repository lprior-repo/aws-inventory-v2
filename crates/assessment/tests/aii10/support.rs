#![allow(
    dead_code,
    reason = "Integration targets import different subsets of this fixture"
)]

use std::error::Error;

use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
};
#[path = "../ais05/support.rs"]
pub(crate) mod edge_support;
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{AccountId, EdgeSource, Region};

const KIND: &str = "aws::s3::Bucket";
const EVIDENCE: &[&str] = &["captured-edge", "physical-id"];

pub(crate) fn with_unverified_graph<T>(
    target_id: &str,
    visit: impl FnOnce(&CanonicalGraph<'_>) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let source = Endpoint::new("123456789012", "us-east-1", "aws::ec2::instance", "owner")?;
    let target = Endpoint::new("123456789012", "us-east-1", KIND, target_id)?;
    let reference = Reference::new(
        &ReferenceScope::new(target.account(), target.region(), target.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        target.id(),
        &[KIND],
    )?;
    let edge = ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("owns", EdgeSource::ReviewedRule),
        reference,
        target,
        EVIDENCE,
    )?;
    let nodes = [source.resource_key()?, target.resource_key()?];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: std::slice::from_ref(&edge),
        evidence: &[],
    })?;
    visit(&graph)
}

pub(crate) fn with_two_endpoint_graph<T>(
    first: (&str, &str, &str),
    second: (&str, &str, &str),
    visit: impl FnOnce(&CanonicalGraph<'_>) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let first_account = AccountId::parse(first.0)?;
    let first_region = Region::parse(first.1)?;
    let second_account = AccountId::parse(second.0)?;
    let second_region = Region::parse(second.1)?;
    let first_target = Endpoint::new(first_account.as_str(), first_region.as_str(), KIND, first.2)?;
    let second_target = Endpoint::new(
        second_account.as_str(),
        second_region.as_str(),
        KIND,
        second.2,
    )?;
    let first_reference = Reference::new(
        &ReferenceScope::new(
            first_target.account(),
            first_target.region(),
            first_target.kind(),
        ),
        RelationTargetMode::CanonicalId,
        &[],
        first_target.id(),
        &[KIND],
    )?;
    let second_reference = Reference::new(
        &ReferenceScope::new(
            second_target.account(),
            second_target.region(),
            second_target.kind(),
        ),
        RelationTargetMode::CanonicalId,
        &[],
        second_target.id(),
        &[KIND],
    )?;
    let edges = [
        edge_support::resolved_outcome_for(
            first_target,
            "owns",
            EdgeSource::ReviewedRule,
            first_reference,
            first_target,
            EVIDENCE,
        )?,
        edge_support::resolved_outcome_for(
            second_target,
            "owns",
            EdgeSource::ReviewedRule,
            second_reference,
            second_target,
            EVIDENCE,
        )?,
    ];
    let nodes = [first_target.resource_key()?, second_target.resource_key()?];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    })?;
    visit(&graph)
}

pub(crate) fn with_cross_scope_graph<T>(
    visit: impl FnOnce(&CanonicalGraph<'_>) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    with_two_endpoint_graph(
        ("123456789012", "us-east-1", "bucket-1"),
        ("123456789012", "us-west-2", "bucket-1"),
        visit,
    )
}

pub(crate) fn with_cross_account_graph<T>(
    visit: impl FnOnce(&CanonicalGraph<'_>) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    with_two_endpoint_graph(
        ("123456789012", "us-east-1", "bucket-1"),
        ("210987654321", "us-east-1", "bucket-1"),
        visit,
    )
}

pub(crate) fn with_cross_kind_graph<T>(
    visit: impl FnOnce(&CanonicalGraph<'_>) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let bucket = Endpoint::new(account.as_str(), region.as_str(), KIND, "bucket-1")?;
    let instance_kind = "aws::ec2::Instance";
    let instance = Endpoint::new(account.as_str(), region.as_str(), instance_kind, "bucket-1")?;
    let bucket_reference = Reference::new(
        &ReferenceScope::new(bucket.account(), bucket.region(), bucket.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        bucket.id(),
        &[KIND],
    )?;
    let instance_reference = Reference::new(
        &ReferenceScope::new(instance.account(), instance.region(), instance.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        instance.id(),
        &[instance_kind],
    )?;
    let edges = [
        edge_support::resolved_outcome_for(
            bucket,
            "owns",
            EdgeSource::ReviewedRule,
            bucket_reference,
            bucket,
            EVIDENCE,
        )?,
        edge_support::resolved_outcome_for(
            instance,
            "owns",
            EdgeSource::ReviewedRule,
            instance_reference,
            instance,
            EVIDENCE,
        )?,
    ];
    let nodes = [bucket.resource_key()?, instance.resource_key()?];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    })?;
    visit(&graph)
}

pub(crate) fn with_verified_graph<T>(
    target_id: &str,
    coverage: SnapshotCoverage,
    visit: impl FnOnce(&CanonicalGraph<'_>) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    with_verified_graph_of_kind(KIND, target_id, coverage, visit)
}

pub(crate) fn with_verified_graph_of_kind<T>(
    kind: &str,
    target_id: &str,
    coverage: SnapshotCoverage,
    visit: impl FnOnce(&CanonicalGraph<'_>) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let source = Endpoint::new(
        account.as_str(),
        region.as_str(),
        "aws::ec2::instance",
        "owner",
    )?;
    let target = Endpoint::new(account.as_str(), region.as_str(), kind, target_id)?;
    let reference = Reference::new(
        &ReferenceScope::new(target.account(), target.region(), target.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        target.id(),
        &[kind],
    )?;
    let edge = edge_support::resolved_outcome_for(
        source,
        "owns",
        EdgeSource::ReviewedRule,
        reference,
        target,
        EVIDENCE,
    )?;
    let nodes = [source.resource_key()?, target.resource_key()?];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage,
        nodes: &nodes,
        edges: std::slice::from_ref(&edge),
        evidence: &[],
    })?;
    visit(&graph)
}
