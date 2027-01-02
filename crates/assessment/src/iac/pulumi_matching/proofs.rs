use super::decision::{aws_resource_type_matches_kind, exact_id_matches, is_aws_resource};
use super::{PulumiProviderReference, PulumiProviderScope, PulumiUnresolvedReason};
use crate::iac::pulumi_export::parse_pulumi_export;
use crate::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use crate::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{AccountId, EdgeSource, Kind, Region, ResourceId, ResourceKey};

const COMPONENT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::Group::component","type":"Group","custom":false}]}}"#;
const EXACT_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","id":"bucket-1"}]}}"#;
const UNKNOWN_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","id":"bucket-2"}]}}"#;
const PROVIDER: &str = "urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id";

#[kani::proof]
#[kani::unwind(8)]
fn exact_physical_id_and_typed_kind_are_required() {
    assert!(is_aws_resource("aws:s3/bucket:Bucket"));
    assert!(aws_resource_type_matches_kind(
        "aws:s3/bucket:Bucket",
        "aws::s3::Bucket"
    ));
    assert!(exact_id_matches("bucket-1", "bucket-1"));
    assert!(!exact_id_matches("bucket-1", "bucket-10"));
    assert!(!aws_resource_type_matches_kind(
        "aws:s3/bucket:Bucket",
        "aws::ec2::Instance"
    ));
    kani::cover!(exact_id_matches("bucket-1", "bucket-1"));
    kani::cover!(!exact_id_matches("bucket-1", "bucket-10"));
}

#[kani::proof]
#[kani::unwind(16)]
fn component_without_provider_id_is_retained_as_non_cloud() {
    let export = match parse_pulumi_export(COMPONENT) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(export.resources().first(), Some(component)
        if component.resource_type() == "Group" && component.id().is_none()));
    let handled = with_empty_graph(|graph| {
        let matches = match super::match_pulumi_export(&export, graph, &[]) {
            Ok(value) => value,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(matches!(matches.as_slice(),
            [super::PulumiResourceMatch::NonCloud { declaration }]
                if declaration.id().is_none() && declaration.resource_type() == "Group"));
        kani::cover!(matches.len() == 1);
    });
    assert!(handled);
}

#[kani::proof]
#[kani::unwind(320)]
fn production_matcher_rejects_unverified_identity_and_reports_unknown_id() {
    verify_reason(EXACT_EXPORT, PulumiUnresolvedReason::UnverifiedEvidence);
    verify_reason(UNKNOWN_EXPORT, PulumiUnresolvedReason::UnknownId);
}

fn verify_reason(export_bytes: &[u8], expected: PulumiUnresolvedReason) {
    let export = match parse_pulumi_export(export_bytes) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let provider = match PulumiProviderReference::parse(PROVIDER) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let account = match AccountId::parse("123456789012") {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let region = match Region::parse("us-east-1") {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let scopes = [PulumiProviderScope {
        provider: &provider,
        account: &account,
        region: &region,
    }];
    let handled = with_unverified_graph(|graph| {
        let matches = match super::match_pulumi_export(&export, graph, &scopes) {
            Ok(value) => value,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(matches!(matches.as_slice(),
            [super::PulumiResourceMatch::Unresolved { reason, .. }] if *reason == expected));
        kani::cover!(matches.len() == 1);
    });
    assert!(handled);
}

fn with_unverified_graph(run: impl FnOnce(&CanonicalGraph<'_>)) -> bool {
    let account = match AccountId::parse("123456789012") {
        Ok(value) => value,
        Err(_) => return false,
    };
    let region = match Region::parse("us-east-1") {
        Ok(value) => value,
        Err(_) => return false,
    };
    let owner = match resource_key("aws::ec2::Instance", "owner", &account, &region) {
        Some(value) => value,
        None => return false,
    };
    let target = match resource_key("aws::s3::Bucket", "bucket-1", &account, &region) {
        Some(value) => value,
        None => return false,
    };
    let edge = match unverified_edge(&owner, &target) {
        Some(value) => value,
        None => return false,
    };
    let nodes = [owner, target];
    let graph = match CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: std::slice::from_ref(&edge),
        evidence: &[],
    }) {
        Ok(value) => value,
        Err(_) => return false,
    };
    run(&graph);
    true
}

fn with_empty_graph(run: impl FnOnce(&CanonicalGraph<'_>)) -> bool {
    let nodes = [];
    let edges = [];
    let evidence = [];
    let graph = match CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &evidence,
    }) {
        Ok(value) => value,
        Err(_) => return false,
    };
    run(&graph);
    true
}

fn resource_key(kind: &str, id: &str, account: &AccountId, region: &Region) -> Option<ResourceKey> {
    Some(ResourceKey {
        account: account.clone(),
        region: region.clone(),
        kind: Kind::parse(kind).ok()?,
        id: ResourceId::parse(id).ok()?,
    })
}

fn unverified_edge<'a>(
    owner: &'a ResourceKey,
    target: &'a ResourceKey,
) -> Option<ReferenceOutcome<'a>> {
    let from = endpoint(owner)?;
    let to = endpoint(target)?;
    let reference = Reference::new(
        &ReferenceScope::new(
            target.account.as_str(),
            target.region.as_str(),
            target.kind.as_str(),
        ),
        RelationTargetMode::CanonicalId,
        &[],
        target.id.as_str(),
        &["aws::s3::Bucket"],
    )
    .ok()?;
    ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new("owns", EdgeSource::ReviewedRule),
        reference,
        to,
        &["captured-edge", "physical-id"],
    )
    .ok()
}

fn endpoint(key: &ResourceKey) -> Option<Endpoint<'_>> {
    Endpoint::new(
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    )
    .ok()
}
