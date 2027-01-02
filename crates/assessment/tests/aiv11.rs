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
use inventory_assessment::maps::ownership::{
    OwnershipError, OwnershipEvidence, OwnershipPublication, OwnershipStatus, OwnershipView,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{AccountId, EdgeSource, ResourceKey};
#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;

fn account(value: &str) -> Result<AccountId, inventory_core::inventory::InventoryError> {
    AccountId::parse(value)
}

fn key(account: &str, id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::key_with(account, "us-east-1", "aws::ec2::instance", id)
}

fn ownership_edge()
-> Result<ReferenceOutcome<'static>, inventory_assessment::snapshot::s05::CodecError> {
    let from = Endpoint::new("111111111111", "us-east-1", "aws::ec2::instance", "i-a")?;
    let to = Endpoint::new("222222222222", "us-east-1", "aws::ec2::instance", "i-b")?;
    let target = Reference::new(
        &ReferenceScope::new("222222222222", "us-east-1", "aws::ec2::instance"),
        RelationTargetMode::CanonicalId,
        &[],
        "i-b",
        &["aws::ec2::instance"],
    )?;
    ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new("REFERENCES", EdgeSource::ReviewedRule),
        target,
        to,
        &["owner-edge-fixture"],
    )
}

#[test]
fn resolved_and_unresolved_resources_group_with_exact_provenance()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("222222222222", "i-b")?, key("111111111111", "i-a")?];
    let edges = [ownership_edge()?];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let owner_a = account("111111111111")?;
    let empty_owner = account("333333333333")?;
    let model_owner = account("444444444444")?;
    let ownership_evidence = [
        OwnershipEvidence::Resolved {
            resource: &nodes[1],
            owner: &owner_a,
            source: EdgeSource::ReviewedRule,
        },
        OwnershipEvidence::Unresolved {
            resource: &nodes[0],
            source: EdgeSource::Model,
        },
        OwnershipEvidence::Owner {
            owner: &empty_owner,
            source: EdgeSource::InferredExact,
        },
        OwnershipEvidence::Owner {
            owner: &model_owner,
            source: EdgeSource::Model,
        },
    ];

    let view = OwnershipView::from_snapshot(&input, &ownership_evidence)?;
    assert_eq!(view.coverage(), SnapshotCoverage::Complete);
    assert_eq!(view.owner_groups().len(), 2);
    let group_a = view
        .owner_groups()
        .iter()
        .find(|group| group.owner() == &owner_a)
        .ok_or("resolved owner group was omitted")?;
    assert_eq!(group_a.status(), OwnershipStatus::VerifiedOwner);
    assert_eq!(group_a.resources(), &[&nodes[1]]);
    assert_eq!(group_a.evidence(), &[&ownership_evidence[0]]);
    let group_empty = view
        .owner_groups()
        .iter()
        .find(|group| group.owner() == &empty_owner)
        .ok_or("positively evidenced empty owner was omitted")?;
    assert!(group_empty.resources().is_empty());
    assert_eq!(group_empty.status(), OwnershipStatus::Unknown);
    assert_eq!(group_empty.evidence(), &[&ownership_evidence[2]]);
    assert!(
        !view
            .owner_groups()
            .iter()
            .any(|group| group.owner() == &model_owner)
    );
    assert_eq!(view.unresolved().status(), OwnershipStatus::Unknown);
    assert_eq!(view.unresolved().resources(), &[&nodes[0]]);
    assert_eq!(view.unresolved().evidence(), &[&ownership_evidence[1]]);
    assert_eq!(view.edges(), &[&edges[0]]);
    assert_eq!(view.edges()[0].relation(), "REFERENCES");
    assert_eq!(view.edges()[0].provenance(), EdgeSource::ReviewedRule);
    assert_eq!(view.edges()[0].evidence_keys(), &["owner-edge-fixture"]);
    Ok(())
}

#[test]
fn missing_ownership_evidence_is_unknown_and_replaces_prior_publication()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("111111111111", "i-a")?, key("222222222222", "i-b")?];
    let empty_edges = [];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &empty_edges,
        evidence: &[],
    };
    let owner = account("111111111111")?;
    let valid_evidence = [
        OwnershipEvidence::Resolved {
            resource: &nodes[0],
            owner: &owner,
            source: EdgeSource::ReviewedRule,
        },
        OwnershipEvidence::Unresolved {
            resource: &nodes[1],
            source: EdgeSource::Model,
        },
    ];
    let mut publication = OwnershipPublication::default();
    publication.replace(&input, &valid_evidence)?;
    let published = publication.get().ok_or("accepted view was not published")?;
    assert_eq!(published.owner_groups().len(), 1);
    assert_eq!(published.owner_groups()[0].resources(), &[&nodes[0]]);
    assert_eq!(published.unresolved().resources(), &[&nodes[1]]);

    let duplicate_evidence = [valid_evidence[0], valid_evidence[0]];
    let error = publication
        .replace(&input, &duplicate_evidence)
        .expect_err("duplicate ownership evidence must be rejected");
    assert!(matches!(
        error,
        OwnershipError::DuplicateResourceEvidence(_)
    ));
    assert!(publication.get().is_none());

    publication.replace(&input, &valid_evidence)?;
    let after_rejection = publication
        .get()
        .ok_or("valid replacement after rejection was not published")?;
    assert_eq!(after_rejection.owner_groups().len(), 1);
    assert_eq!(after_rejection.owner_groups()[0].resources(), &[&nodes[0]]);
    assert_eq!(after_rejection.unresolved().resources(), &[&nodes[1]]);

    publication.replace(&input, &valid_evidence)?;
    let repeated = publication
        .get()
        .ok_or("repeated accepted view was not published")?;
    assert_eq!(repeated.owner_groups()[0].resources(), &[&nodes[0]]);
    assert_eq!(repeated.unresolved().resources(), &[&nodes[1]]);

    let missing_evidence = [valid_evidence[0]];
    publication.replace(&input, &missing_evidence)?;
    let missing = publication
        .get()
        .ok_or("view with missing ownership evidence was not published")?;
    assert_eq!(missing.owner_groups().len(), 1);
    assert_eq!(missing.owner_groups()[0].resources(), &[&nodes[0]]);
    assert_eq!(missing.unresolved().status(), OwnershipStatus::Unknown);
    assert_eq!(missing.unresolved().resources(), &[&nodes[1]]);
    assert!(missing.unresolved().evidence().is_empty());
    assert_eq!(missing.ownership_evidence(), &[&missing_evidence[0]]);
    Ok(())
}

#[test]
fn different_owner_for_same_resource_is_rejected_and_valid_recovery_publishes()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("111111111111", "i-a")?];
    let resource = nodes.first().ok_or("missing fixture resource")?;
    let edges = [];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let first_owner = account("111111111111")?;
    let different_owner = account("222222222222")?;
    let first_row = OwnershipEvidence::Resolved {
        resource,
        owner: &first_owner,
        source: EdgeSource::ReviewedRule,
    };
    let first_evidence = [first_row];
    let mut publication = OwnershipPublication::default();
    publication.replace(&input, &first_evidence)?;
    let initial = publication.get().ok_or("missing initial view")?;
    let [initial_group] = initial.owner_groups() else {
        return Err("expected exactly one initial owner group".into());
    };
    if initial_group.owner() != &first_owner {
        return Err("initial owner group changed".into());
    }

    let different_row = OwnershipEvidence::Resolved {
        resource,
        owner: &different_owner,
        source: EdgeSource::ReviewedRule,
    };
    let conflicting_evidence = [first_row, different_row];
    let error = match publication.replace(&input, &conflicting_evidence) {
        Err(error) => error,
        Ok(()) => return Err("conflicting resource evidence was accepted".into()),
    };
    match error {
        OwnershipError::DuplicateResourceEvidence(duplicate) if &duplicate == resource => {}
        _ => return Err("conflicting owner did not follow duplicate-resource policy".into()),
    }
    if publication.get().is_some() {
        return Err("rejected replacement retained a stale view".into());
    }

    let recovery_evidence = [different_row];
    publication.replace(&input, &recovery_evidence)?;
    let recovered = publication.get().ok_or("missing recovered view")?;
    let [recovered_group] = recovered.owner_groups() else {
        return Err("expected exactly one recovered owner group".into());
    };
    if recovered_group.owner() != &different_owner {
        return Err("recovery did not publish the different owner".into());
    }
    if recovered_group.resources() != [resource] {
        return Err("recovery published incorrect resource grouping".into());
    }
    if !recovered.unresolved().resources().is_empty() {
        return Err("recovered resource remained unresolved".into());
    }
    Ok(())
}

#[test]
fn unverified_resolved_owner_evidence_stays_in_the_unknown_group()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("222222222222", "i-b")?];
    let edges = [];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let owner = account("222222222222")?;
    let ownership_evidence = [OwnershipEvidence::Resolved {
        resource: &nodes[0],
        owner: &owner,
        source: EdgeSource::Model,
    }];

    let view = OwnershipView::from_snapshot(&input, &ownership_evidence)?;
    assert!(view.owner_groups().is_empty());
    assert_eq!(view.unresolved().status(), OwnershipStatus::Unknown);
    assert_eq!(view.unresolved().resources(), &[&nodes[0]]);
    assert_eq!(view.unresolved().evidence(), &[&ownership_evidence[0]]);
    Ok(())
}

#[test]
fn empty_owner_is_retained_only_with_positive_owner_evidence()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [];
    let edges = [];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let owner = account("123456789012")?;
    let model_owner = account("222222222222")?;
    let positive_evidence = [
        OwnershipEvidence::Owner {
            owner: &owner,
            source: EdgeSource::ReviewedRule,
        },
        OwnershipEvidence::Owner {
            owner: &model_owner,
            source: EdgeSource::Model,
        },
    ];
    let view = OwnershipView::from_snapshot(&input, &positive_evidence)?;
    assert_eq!(view.owner_groups().len(), 1);
    assert_eq!(view.owner_groups()[0].owner(), &owner);
    assert!(view.owner_groups()[0].resources().is_empty());
    assert_eq!(view.owner_groups()[0].evidence(), &[&positive_evidence[0]]);

    let without_evidence: [OwnershipEvidence<'_>; 0] = [];
    let resolved_view = OwnershipView::from_snapshot(&input, &without_evidence)?;
    assert!(resolved_view.owner_groups().is_empty());
    assert!(resolved_view.unresolved().resources().is_empty());
    Ok(())
}
