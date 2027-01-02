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

use inventory_assessment::maps::account::{
    AccountCoverage, AccountError, AccountEvidence, AccountOutcome, AccountPublication,
    AccountSnapshot,
};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope, Resolution,
    ResolutionStatus,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{
    AccountId, EdgeSource, InventoryError, OperationId, Region, ResourceKey, ScopeKey,
    ScopeOutcome, ServiceId,
};

#[path = "aiv04/acceptance.rs"]
mod acceptance;
#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "aiv04/boundary.rs"]
mod boundary;
#[path = "aiv04/replay.rs"]
mod replay;

fn account(value: &str) -> Result<AccountId, inventory_core::inventory::InventoryError> {
    AccountId::parse(value)
}

fn key(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::key_with(account, region, kind, id)
}

fn scope(
    account: &str,
    region: &str,
    operation: &str,
) -> Result<ScopeKey, inventory_core::inventory::InventoryError> {
    ScopeKey::new(
        AccountId::parse(account)?,
        Region::parse(region)?,
        ServiceId::parse("ec2")?,
        OperationId::parse(operation)?,
        None,
    )
}

fn endpoint<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Endpoint<'a>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::endpoint_with(account, region, kind, id)
}

fn reference<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Reference<'a>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::reference_with(account, region, kind, id)
}

fn resolved_edge<'a>(
    source_account: &'a str,
    source_region: &'a str,
    source_id: &'a str,
    target_account: &'a str,
    target_region: &'a str,
    target_id: &'a str,
    evidence: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    ReferenceOutcome::resolved(
        endpoint(
            source_account,
            source_region,
            "aws::ec2::instance",
            source_id,
        )?,
        &ReferenceRelation::new("attaches", EdgeSource::ReviewedRule),
        reference(target_account, target_region, "aws::ec2::volume", target_id)?,
        endpoint(target_account, target_region, "aws::ec2::volume", target_id)?,
        evidence,
    )
}

fn ambiguous_edge<'a>(
    account: &'a str,
    region: &'a str,
    source_id: &'a str,
    candidate_ids: [&'a str; 2],
    evidence: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    let candidates = [
        endpoint(account, region, "aws::ec2::volume", candidate_ids[0])?,
        endpoint(account, region, "aws::ec2::volume", candidate_ids[1])?,
    ];
    let target = Reference::new(
        &ReferenceScope::new(account, region, "aws::ec2::volume"),
        RelationTargetMode::SelectedFields,
        &[101],
        "candidate-a",
        &["aws::ec2::volume"],
    )?;
    ReferenceOutcome::ambiguous(
        endpoint(account, region, "aws::ec2::instance", source_id)?,
        &ReferenceRelation::new("references", EdgeSource::Model),
        target,
        &candidates,
        evidence,
    )
}

fn unresolved_edge<'a>(
    account: &'a str,
    region: &'a str,
    source_id: &'a str,
    target_id: &'a str,
    evidence: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    ReferenceOutcome::unresolved(
        endpoint(account, region, "aws::ec2::instance", source_id)?,
        &ReferenceRelation::new("references", EdgeSource::Model),
        reference(account, region, "aws::ec2::volume", target_id)?,
        evidence,
    )
}

fn graph<'a>(
    coverage: SnapshotCoverage,
    resources: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
) -> Result<CanonicalGraph<'a>, inventory_assessment::maps::graph::GraphError> {
    aiv_common::canonical_graph(resources, edges, coverage)
}

fn evidence<'a>(
    account: &'a AccountId,
    outcome: Option<ScopeOutcome>,
    graph: &'a CanonicalGraph<'a>,
    scopes: &'a [(ScopeKey, ScopeOutcome)],
) -> AccountEvidence<'a, 'a> {
    AccountEvidence {
        account,
        outcome: outcome.map(|status| AccountOutcome::new(account, status)),
        graph,
        scopes,
    }
}
