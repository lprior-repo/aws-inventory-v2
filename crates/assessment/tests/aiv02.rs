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

use inventory_assessment::maps::graph::{SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::organization::{
    MAX_ORGANIZATION_EDGES, ORGANIZATION_ACCOUNT_KIND, ORGANIZATION_KIND,
    ORGANIZATION_MEMBERSHIP_RELATION, OrganizationProjection, OrganizationPublication,
};
use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome, ReferenceRelation,
};
use inventory_assessment::snapshot::s06::RecordOutcome;
use inventory_core::inventory::{EdgeSource, Observation, ResourceKey};
use inventory_core::record::{Exclusions, ValueRef, scalar_record};
use sha2::{Digest, Sha256};

#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "../test_support/census.rs"]
mod census;

const MANAGEMENT_ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";

fn key(kind: &str, id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::key_with(MANAGEMENT_ACCOUNT, REGION, kind, id)
}

fn endpoint<'a>(
    kind: &'a str,
    id: &'a str,
) -> Result<Endpoint<'a>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::endpoint_with(MANAGEMENT_ACCOUNT, REGION, kind, id)
}

fn reference<'a>(
    kind: &'a str,
    id: &'a str,
) -> Result<Reference<'a>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::reference_with(MANAGEMENT_ACCOUNT, REGION, kind, id)
}

fn section_frame(
    kind: SectionKind,
    count: u32,
    offset: usize,
    bytes: &[u8],
) -> Result<SectionFrame, Box<dyn std::error::Error>> {
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count,
        offset: u64::try_from(offset)?,
        length: u64::try_from(bytes.len())?,
        digest: Sha256::digest(bytes).into(),
    })
}

fn membership_evidence_snapshot(
    entries: &[EndpointEvidence<'_>; 2],
) -> Result<(SectionDirectory, Vec<u8>), Box<dyn std::error::Error>> {
    let mut record_bytes = Vec::new();
    EndpointEvidenceSet::encode_records(
        entries,
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut record_bytes),
    )?;
    let authority = census::complete(u32::try_from(entries.len())?, 7);
    let authority_bytes = authority.encode()?;
    let mut file = vec![0; 256];
    let records_offset = file.len();
    file.extend_from_slice(&record_bytes);
    let authority_offset = file.len();
    file.extend_from_slice(&authority_bytes);
    let frames = vec![
        section_frame(
            SectionKind::Records,
            u32::try_from(entries.len())?,
            records_offset,
            &record_bytes,
        )?,
        section_frame(
            SectionKind::Authority,
            u32::try_from(authority.scopes.len())?,
            authority_offset,
            &authority_bytes,
        )?,
    ];
    let directory =
        SectionDirectory::build((1 << 6) | (1 << 5), frames, u64::try_from(file.len())?)?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or("section directory exceeds fixture header")?
        .copy_from_slice(&header);
    Ok((directory, file))
}

fn membership<'a>(
    account_id: &'a str,
    organization_id: &'a str,
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    membership_with_evidence(
        account_id,
        organization_id,
        &[
            "organization-membership-source",
            "organization-membership-trace",
        ],
    )
}

fn membership_with_evidence<'a>(
    account_id: &'a str,
    organization_id: &'a str,
    evidence_keys: &[&'a str],
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    let from = endpoint(ORGANIZATION_ACCOUNT_KIND, account_id)?;
    let to = endpoint(ORGANIZATION_KIND, organization_id)?;
    let target = reference(ORGANIZATION_KIND, organization_id)?;
    let source_observation = Observation::new(
        from.resource_key()?,
        scalar_record(ValueRef::Text("organization-membership-source"))?,
        &Exclusions::none(),
        None,
    )?;
    let target_observation = Observation::new(
        to.resource_key()?,
        scalar_record(ValueRef::Text(organization_id))?,
        &Exclusions::none(),
        None,
    )?;
    let source_entry = EndpointEvidence::new(&source_observation, &[]);
    let target_entry = EndpointEvidence::new(&target_observation, &[]);
    let entries = if from < to {
        [source_entry, target_entry]
    } else {
        [target_entry, source_entry]
    };

    let (directory, file) = membership_evidence_snapshot(&entries)?;
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    Ok(ReferenceOutcome::resolved_with_evidence(
        from,
        &ReferenceRelation::new(ORGANIZATION_MEMBERSHIP_RELATION, EdgeSource::ReviewedRule),
        target,
        to,
        &(&evidence, evidence_keys),
    )?)
}

fn untraceable_membership<'a>(
    account_id: &'a str,
    organization_id: &'a str,
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    membership_with_evidence(
        account_id,
        organization_id,
        &["organization-membership-fixture"],
    )
}

fn model_resolved_membership<'a>(
    account_id: &'a str,
    organization_id: &'a str,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    ReferenceOutcome::resolved(
        endpoint(ORGANIZATION_ACCOUNT_KIND, account_id)?,
        &ReferenceRelation::new(ORGANIZATION_MEMBERSHIP_RELATION, EdgeSource::Model),
        reference(ORGANIZATION_KIND, organization_id)?,
        endpoint(ORGANIZATION_KIND, organization_id)?,
        &[
            "model-organization-membership-source",
            "model-organization-membership-trace",
        ],
    )
}

fn unresolved_membership<'a>(
    account_id: &'a str,
    organization_id: &'a str,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    ReferenceOutcome::unresolved(
        endpoint(ORGANIZATION_ACCOUNT_KIND, account_id)?,
        &ReferenceRelation::new(ORGANIZATION_MEMBERSHIP_RELATION, EdgeSource::Model),
        reference(ORGANIZATION_KIND, organization_id)?,
        &["unresolved-organization-membership-fixture"],
    )
}

fn snapshot<'a>(
    coverage: SnapshotCoverage,
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
) -> SnapshotEvidence<'a> {
    SnapshotEvidence {
        coverage,
        nodes,
        edges,
        evidence: &[],
    }
}

#[test]
fn resolved_accounts_are_each_projected_once_under_their_organization()
-> Result<(), Box<dyn std::error::Error>> {
    let organizations = [
        key(ORGANIZATION_KIND, "o-first")?,
        key(ORGANIZATION_KIND, "o-second")?,
    ];
    let accounts = [
        key(ORGANIZATION_ACCOUNT_KIND, "222222222222")?,
        key(ORGANIZATION_ACCOUNT_KIND, "333333333333")?,
    ];
    let nodes = [
        accounts[1].clone(),
        organizations[1].clone(),
        accounts[0].clone(),
        organizations[0].clone(),
    ];
    let edges = [
        membership("333333333333", "o-second")?,
        membership("222222222222", "o-first")?,
        membership("222222222222", "o-first")?,
    ];
    let input = snapshot(SnapshotCoverage::Complete, &nodes, &edges);
    let projection = OrganizationProjection::from_snapshot(&input)?;

    assert_eq!(projection.coverage(), SnapshotCoverage::Complete);
    assert_eq!(projection.owner_coverage(), SnapshotCoverage::Complete);
    assert!(projection.unassigned().is_empty());
    let [first, second] = projection.organizations() else {
        return Err("organization evidence was not retained".into());
    };
    assert_eq!(first.key(), &organizations[0]);
    assert_eq!(first.accounts(), &[&accounts[0]]);
    assert_eq!(second.key(), &organizations[1]);
    assert_eq!(second.accounts(), &[&accounts[1]]);
    assert_eq!(
        projection
            .organizations()
            .iter()
            .flat_map(|organization| organization.accounts())
            .filter(|account| **account == &accounts[0])
            .count(),
        1
    );
    assert_eq!(projection.nodes().len(), 4);
    assert_eq!(projection.edges().len(), 3);
    assert!(projection.evidence().is_empty());

    let mut publication = OrganizationPublication::default();
    publication.replace(&input)?;
    let published = publication
        .get()
        .ok_or("organization projection was not published")?;
    assert_eq!(published.organizations(), projection.organizations());
    assert_eq!(published.unassigned(), projection.unassigned());
    assert_eq!(published.owner_coverage(), projection.owner_coverage());
    Ok(())
}

#[test]
fn organization_edge_bound_is_enforced_at_the_publication_boundary()
-> Result<(), Box<dyn std::error::Error>> {
    let organization = key(ORGANIZATION_KIND, "o-known")?;
    let account = key(ORGANIZATION_ACCOUNT_KIND, "222222222222")?;
    let nodes = [organization, account];
    let accepted_edges = [membership("222222222222", "o-known")?];
    let boundary_edges = vec![accepted_edges[0].clone(); MAX_ORGANIZATION_EDGES];
    let boundary_input = snapshot(SnapshotCoverage::Complete, &nodes, &boundary_edges);
    let oversized_edges = vec![accepted_edges[0].clone(); MAX_ORGANIZATION_EDGES + 1];
    let oversized_input = snapshot(SnapshotCoverage::Complete, &nodes, &oversized_edges);
    let mut publication = OrganizationPublication::default();

    publication.replace(&boundary_input)?;
    assert_eq!(
        publication
            .get()
            .ok_or("at-limit organization graph was not published")?
            .edges()
            .len(),
        MAX_ORGANIZATION_EDGES
    );
    let error = publication
        .replace(&oversized_input)
        .expect_err("over-limit organization edges must be rejected");
    match error {
        inventory_assessment::maps::organization::OrganizationError::Graph(
            inventory_assessment::maps::graph::GraphError::EdgeLimitExceeded { actual, limit },
        ) => {
            assert_eq!(actual, MAX_ORGANIZATION_EDGES + 1);
            assert_eq!(limit, MAX_ORGANIZATION_EDGES);
        }
        _ => return Err("unexpected error for over-limit organization edges".into()),
    }
    assert!(publication.get().is_none());
    Ok(())
}

#[test]
fn unresolved_owner_after_success_remains_visible_and_does_not_retain_stale_assignment()
-> Result<(), Box<dyn std::error::Error>> {
    let organization = key(ORGANIZATION_KIND, "o-known")?;
    let account = key(ORGANIZATION_ACCOUNT_KIND, "222222222222")?;
    let nodes = [organization.clone(), account.clone()];
    let accepted_edges = [membership("222222222222", "o-known")?];
    let accepted_input = snapshot(SnapshotCoverage::Complete, &nodes, &accepted_edges);
    let unresolved_edges = [unresolved_membership("222222222222", "o-missing")?];
    let unresolved_input = snapshot(SnapshotCoverage::Complete, &nodes, &unresolved_edges);
    let mut publication = OrganizationPublication::default();

    publication.replace(&accepted_input)?;
    let accepted = publication
        .get()
        .ok_or("resolved membership was not published")?;
    assert_eq!(accepted.organizations()[0].accounts(), &[&account]);
    assert!(accepted.unassigned().is_empty());

    publication.replace(&unresolved_input)?;
    let unresolved = publication
        .get()
        .ok_or("unresolved membership result was not published")?;
    assert_eq!(unresolved.coverage(), SnapshotCoverage::Complete);
    assert_eq!(unresolved.owner_coverage(), SnapshotCoverage::Partial);
    assert!(unresolved.organizations()[0].accounts().is_empty());
    assert_eq!(unresolved.unassigned(), &[&account]);
    Ok(())
}

#[test]
fn resolved_owner_absent_from_snapshot_is_rejected_without_stale_publication()
-> Result<(), Box<dyn std::error::Error>> {
    let account = key(ORGANIZATION_ACCOUNT_KIND, "222222222222")?;
    let nodes = [account.clone()];
    let unresolved_edges = [unresolved_membership("222222222222", "o-missing")?];
    let accepted = snapshot(SnapshotCoverage::Complete, &nodes, &unresolved_edges);
    let mut publication = OrganizationPublication::default();
    publication.replace(&accepted)?;
    assert_eq!(
        publication
            .get()
            .ok_or("unresolved account was not published")?
            .unassigned(),
        &[&account]
    );

    let resolved_missing = [membership("222222222222", "o-absent")?];
    assert!(matches!(
        publication.replace(&snapshot(
            SnapshotCoverage::Complete,
            &nodes,
            &resolved_missing,
        )),
        Err(
            inventory_assessment::maps::organization::OrganizationError::Graph(
                inventory_assessment::maps::graph::GraphError::ResolvedTargetMissing
            )
        )
    ));
    assert!(publication.get().is_none());
    Ok(())
}

#[test]
fn failed_or_unobserved_graph_coverage_is_not_projected_as_organization_absence()
-> Result<(), Box<dyn std::error::Error>> {
    let organization = key(ORGANIZATION_KIND, "o-partial")?;
    let rows = [organization.clone()];
    let partial =
        OrganizationProjection::from_snapshot(&snapshot(SnapshotCoverage::Partial, &rows, &[]))?;
    assert_eq!(partial.coverage(), SnapshotCoverage::Partial);
    assert_eq!(partial.organizations().len(), 1);
    assert_eq!(partial.organizations()[0].key(), &organization);

    for coverage in [SnapshotCoverage::Failed, SnapshotCoverage::Unobserved] {
        assert!(matches!(
            OrganizationProjection::from_snapshot(&snapshot(coverage, &rows, &[])),
            Err(
                inventory_assessment::maps::organization::OrganizationError::Graph(
                    inventory_assessment::maps::graph::GraphError::CoverageUnavailable(_)
                )
            )
        ));
    }
    Ok(())
}

#[test]
fn organization_without_accounts_is_retained_only_when_present_in_snapshot()
-> Result<(), Box<dyn std::error::Error>> {
    let organization = key(ORGANIZATION_KIND, "o-empty")?;
    let present_nodes = [organization.clone()];
    let present = OrganizationProjection::from_snapshot(&snapshot(
        SnapshotCoverage::Complete,
        &present_nodes,
        &[],
    ))?;
    assert_eq!(present.organizations().len(), 1);
    assert_eq!(present.organizations()[0].key(), &organization);
    assert!(present.organizations()[0].accounts().is_empty());
    assert_eq!(present.owner_coverage(), SnapshotCoverage::Unobserved);

    let absent =
        OrganizationProjection::from_snapshot(&snapshot(SnapshotCoverage::Complete, &[], &[]))?;
    assert!(absent.organizations().is_empty());
    assert!(absent.unassigned().is_empty());
    Ok(())
}

#[test]
fn conflicting_resolved_owners_do_not_choose_an_arbitrary_organization()
-> Result<(), Box<dyn std::error::Error>> {
    let organizations = [
        key(ORGANIZATION_KIND, "o-first")?,
        key(ORGANIZATION_KIND, "o-second")?,
    ];
    let account = key(ORGANIZATION_ACCOUNT_KIND, "222222222222")?;
    let nodes = [
        account.clone(),
        organizations[0].clone(),
        organizations[1].clone(),
    ];
    let edges = [
        membership("222222222222", "o-first")?,
        membership("222222222222", "o-second")?,
    ];
    let projection = OrganizationProjection::from_snapshot(&snapshot(
        SnapshotCoverage::Complete,
        &nodes,
        &edges,
    ))?;

    assert!(
        projection
            .organizations()
            .iter()
            .all(|organization| organization.accounts().is_empty())
    );
    assert_eq!(projection.unassigned(), &[&account]);
    assert_eq!(projection.owner_coverage(), SnapshotCoverage::Partial);
    Ok(())
}

#[test]
fn untraceable_owner_evidence_after_success_does_not_retain_assignment()
-> Result<(), Box<dyn std::error::Error>> {
    let organization = key(ORGANIZATION_KIND, "o-known")?;
    let account = key(ORGANIZATION_ACCOUNT_KIND, "222222222222")?;
    let nodes = [organization.clone(), account.clone()];
    let accepted_edges = [membership("222222222222", "o-known")?];
    let accepted_input = snapshot(SnapshotCoverage::Complete, &nodes, &accepted_edges);
    let untraceable_edges = [
        membership("222222222222", "o-known")?,
        untraceable_membership("222222222222", "o-known")?,
    ];
    let untraceable_input = snapshot(SnapshotCoverage::Complete, &nodes, &untraceable_edges);
    let mut publication = OrganizationPublication::default();

    publication.replace(&accepted_input)?;
    assert_eq!(
        publication
            .get()
            .ok_or("resolved membership was not published")?
            .organizations()[0]
            .accounts(),
        &[&account]
    );

    publication.replace(&untraceable_input)?;
    let untraceable = publication
        .get()
        .ok_or("untraceable membership result was not published")?;
    assert_eq!(untraceable.owner_coverage(), SnapshotCoverage::Partial);
    assert!(untraceable.organizations()[0].accounts().is_empty());
    assert_eq!(untraceable.unassigned(), &[&account]);
    assert_eq!(untraceable.edges().len(), 2);
    Ok(())
}

#[test]
fn model_resolved_owners_are_not_admitted_as_verified_memberships()
-> Result<(), Box<dyn std::error::Error>> {
    let organization = key(ORGANIZATION_KIND, "o-known")?;
    let account = key(ORGANIZATION_ACCOUNT_KIND, "222222222222")?;
    let nodes = [organization, account.clone()];
    let edges = [model_resolved_membership("222222222222", "o-known")?];
    let projection = OrganizationProjection::from_snapshot(&snapshot(
        SnapshotCoverage::Complete,
        &nodes,
        &edges,
    ))?;

    assert!(projection.organizations()[0].accounts().is_empty());
    assert_eq!(projection.unassigned(), &[&account]);
    assert_eq!(projection.owner_coverage(), SnapshotCoverage::Partial);
    Ok(())
}
