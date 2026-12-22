use std::error::Error;

use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::snapshot::s05::{Endpoint, Reference};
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
        target.account(),
        target.region(),
        target.kind(),
        RelationTargetMode::CanonicalId,
        &[],
        target.id(),
        &[KIND],
    )?;
    let edge = inventory_assessment::snapshot::s05::ReferenceOutcome::resolved(
        source,
        "owns",
        EdgeSource::ReviewedRule,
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

pub(crate) fn with_cross_scope_graph<T>(
    visit: impl FnOnce(&CanonicalGraph<'_>) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let account = AccountId::parse("123456789012")?;
    let east = Region::parse("us-east-1")?;
    let west = Region::parse("us-west-2")?;
    let east_target = Endpoint::new(account.as_str(), east.as_str(), KIND, "bucket-1")?;
    let west_target = Endpoint::new(account.as_str(), west.as_str(), KIND, "bucket-1")?;
    let east_reference = Reference::new(
        east_target.account(),
        east_target.region(),
        east_target.kind(),
        RelationTargetMode::CanonicalId,
        &[],
        east_target.id(),
        &[KIND],
    )?;
    let west_reference = Reference::new(
        west_target.account(),
        west_target.region(),
        west_target.kind(),
        RelationTargetMode::CanonicalId,
        &[],
        west_target.id(),
        &[KIND],
    )?;
    let edges = [
        edge_support::resolved_outcome_for(
            east_target,
            "owns",
            EdgeSource::ReviewedRule,
            east_reference,
            east_target,
            EVIDENCE,
        )?,
        edge_support::resolved_outcome_for(
            west_target,
            "owns",
            EdgeSource::ReviewedRule,
            west_reference,
            west_target,
            EVIDENCE,
        )?,
    ];
    let nodes = [east_target.resource_key()?, west_target.resource_key()?];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    })?;
    visit(&graph)
}

pub(crate) fn with_cross_account_graph<T>(
    visit: impl FnOnce(&CanonicalGraph<'_>) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let first_account = AccountId::parse("123456789012")?;
    let second_account = AccountId::parse("210987654321")?;
    let region = Region::parse("us-east-1")?;
    let first = Endpoint::new(first_account.as_str(), region.as_str(), KIND, "bucket-1")?;
    let second = Endpoint::new(second_account.as_str(), region.as_str(), KIND, "bucket-1")?;
    let first_reference = Reference::new(
        first.account(),
        first.region(),
        first.kind(),
        RelationTargetMode::CanonicalId,
        &[],
        first.id(),
        &[KIND],
    )?;
    let second_reference = Reference::new(
        second.account(),
        second.region(),
        second.kind(),
        RelationTargetMode::CanonicalId,
        &[],
        second.id(),
        &[KIND],
    )?;
    let edges = [
        edge_support::resolved_outcome_for(
            first,
            "owns",
            EdgeSource::ReviewedRule,
            first_reference,
            first,
            EVIDENCE,
        )?,
        edge_support::resolved_outcome_for(
            second,
            "owns",
            EdgeSource::ReviewedRule,
            second_reference,
            second,
            EVIDENCE,
        )?,
    ];
    let nodes = [first.resource_key()?, second.resource_key()?];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    })?;
    visit(&graph)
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
        bucket.account(),
        bucket.region(),
        bucket.kind(),
        RelationTargetMode::CanonicalId,
        &[],
        bucket.id(),
        &[KIND],
    )?;
    let instance_reference = Reference::new(
        instance.account(),
        instance.region(),
        instance.kind(),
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
        target.account(),
        target.region(),
        target.kind(),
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
