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

use std::error::Error;

use inventory_assessment::iac::cdk_assembly::ArtifactFile;
use inventory_assessment::iac::git_source::{
    SourceKey, SourceKind, SourceProvenance, parse_source_provenance,
};
use inventory_assessment::iac::pulumi_export::{PulumiProviderReference, parse_pulumi_export};
use inventory_assessment::iac::pulumi_matching::{
    PulumiInventoryCandidates, PulumiProviderScope, PulumiResourceMatch, PulumiUnresolvedReason,
    match_pulumi_export, match_pulumi_export_with_candidates,
};
use inventory_assessment::iac::source_association::{
    DeclarationAssociation, PulumiAssociationError, PulumiMatchContext,
    try_visit_pulumi_matches_with, visit_pulumi_matches, visit_pulumi_matches_with_candidates,
};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::snapshot::s05::Endpoint;
use inventory_core::inventory::ResourceKey;
use inventory_core::inventory::{AccountId, Region};

#[path = "aii10/support.rs"]
mod support;

const RESOURCE_TYPE: &str = "aws:s3/bucket:Bucket";
const KIND: &str = "aws::s3::Bucket";
const PROVIDER: &str = "urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id";
const URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket";
const EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","id":"bucket-1"}]}}"#;
const UNKNOWN_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","id":"bucket-2"}]}}"#;
const MULTI_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::first","type":"aws:s3/bucket:Bucket","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","id":"bucket-1"},{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::second","type":"aws:s3/bucket:Bucket","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","id":"bucket-1"}]}}"#;
const NEIGHBOR_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::neighbor","type":"aws:s3/bucket:Bucket","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","id":"bucket-10"}]}}"#;
const REPOSITORY: &str = "https://example.com/inventory";
const REVISION: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OTHER_REVISION: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const ARTIFACT_PATH: &str = "captures/pulumi-export.json";

fn provider_reference()
-> Result<PulumiProviderReference, inventory_assessment::iac::pulumi_export::PulumiError> {
    PulumiProviderReference::parse(PROVIDER)
}

fn export(
    resource_type: &str,
    id: Option<&str>,
) -> Result<
    inventory_assessment::iac::pulumi_export::PulumiExport,
    inventory_assessment::iac::pulumi_export::PulumiError,
> {
    let identity = id.map_or_else(String::new, |value| format!(r#", "id":"{value}""#));
    let urn = format!("urn:pulumi:dev::proj::{resource_type}::bucket");
    let bytes = format!(
        r#"{{"version":3,"deployment":{{"resources":[{{"urn":"{urn}","type":"{resource_type}","custom":true,"provider":"{PROVIDER}"{identity}}}]}}}}"#
    );
    parse_pulumi_export(bytes.as_bytes())
}

fn with_graph<T>(
    target_id: &str,
    visit: impl FnOnce(&CanonicalGraph<'_>) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    support::with_verified_graph(target_id, SnapshotCoverage::Complete, visit)
}

fn with_partial_graph<T>(
    target_id: &str,
    visit: impl FnOnce(&CanonicalGraph<'_>) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    support::with_verified_graph(target_id, SnapshotCoverage::Partial, visit)
}

fn with_unverified_graph<T>(
    target_id: &str,
    visit: impl FnOnce(&CanonicalGraph<'_>) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    support::with_unverified_graph(target_id, visit)
}

fn provider_scope<'a>(
    provider: &'a PulumiProviderReference,
    account: &'a AccountId,
    region: &'a Region,
) -> [PulumiProviderScope<'a>; 1] {
    [PulumiProviderScope {
        provider,
        account,
        region,
    }]
}

#[test]
fn exact_physical_id_links_verified_inventory_through_production_consumer()
-> Result<(), Box<dyn Error>> {
    let parsed = parse_pulumi_export(EXPORT)?;
    let [resource] = parsed.resources() else {
        return Err("expected one Pulumi declaration".into());
    };
    assert_eq!(resource.urn().as_str(), URN);
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = provider_scope(&provider, &account, &region);
    let provenance =
        parse_source_provenance(REPOSITORY, REVISION, ARTIFACT_PATH, SourceKind::Pulumi)?;
    let expected_source = expected_source_key();
    with_graph("bucket-1", |graph| {
        let mut visits = 0usize;
        let mut source_linked = false;
        let mut identity_linked = false;
        visit_pulumi_matches(
            ArtifactFile {
                path: ARTIFACT_PATH,
                bytes: EXPORT,
            },
            REPOSITORY,
            REVISION,
            Some(&provenance),
            graph,
            &scopes,
            |(association, matched)| {
                visits += 1;
                source_linked = matches!(association,
                    DeclarationAssociation::SourceLinked(linked)
                        if linked.source() == expected_source
                            && linked.kind() == SourceKind::Pulumi);
                identity_linked = matches!(matched,
                    PulumiResourceMatch::Linked { declaration, inventory_resource, evidence }
                        if declaration.urn().as_str() == URN
                            && declaration.id() == Some("bucket-1")
                            && inventory_resource.id.as_str() == "bucket-1"
                            && evidence.to().id() == "bucket-1");
            },
        )?;
        assert_eq!(visits, 1);
        assert!(source_linked);
        assert!(identity_linked);
        Ok(())
    })
}

fn expected_source_key() -> SourceKey<'static> {
    SourceKey {
        repository: REPOSITORY,
        revision: REVISION,
        path: ARTIFACT_PATH,
    }
}

fn candidate_key(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(Endpoint::new(account, region, kind, id)?.resource_key()?)
}

fn candidate_rows() -> Result<[ResourceKey; 5], Box<dyn Error>> {
    Ok([
        candidate_key("210987654321", "us-east-1", KIND, "bucket-1")?,
        candidate_key("123456789012", "us-west-2", KIND, "bucket-1")?,
        candidate_key(
            "123456789012",
            "us-east-1",
            "aws::ec2::Instance",
            "bucket-1",
        )?,
        candidate_key("123456789012", "us-east-1", KIND, "bucket-1")?,
        candidate_key("123456789012", "us-east-1", KIND, "bucket-10")?,
    ])
}

fn assert_pre_admission_candidate_decoy(
    decoy: ResourceKey,
    exact: &ResourceKey,
    neighbor: &ResourceKey,
    graph: &CanonicalGraph<'_>,
    scopes: &[PulumiProviderScope<'_>],
    provenance: &SourceProvenance<'_>,
) -> Result<(), Box<dyn Error>> {
    let rows = [exact.clone(), decoy, neighbor.clone()];
    let candidates = PulumiInventoryCandidates::from_pre_admission(&rows)?;
    let parsed = parse_pulumi_export(EXPORT)?;
    let direct = match_pulumi_export_with_candidates(&parsed, graph, candidates, scopes)?;
    assert!(matches!(direct.as_slice(),
        [PulumiResourceMatch::Linked { inventory_resource, .. }]
            if *inventory_resource == exact));
    assert_candidate_neighbor_is_unresolved(graph, candidates, scopes)?;
    let mut visits = 0usize;
    let mut exact_linked = false;
    visit_pulumi_matches_with_candidates(
        ArtifactFile {
            path: ARTIFACT_PATH,
            bytes: EXPORT,
        },
        REPOSITORY,
        REVISION,
        Some(provenance),
        PulumiMatchContext {
            graph,
            candidates,
            provider_scopes: scopes,
        },
        |(association, matched)| {
            visits += 1;
            exact_linked = matches!(association,
                DeclarationAssociation::SourceLinked(linked)
                    if linked.source() == expected_source_key())
                && matches!(matched,
                    PulumiResourceMatch::Linked { inventory_resource, .. }
                        if inventory_resource == exact);
        },
    )?;
    assert_eq!(visits, 1);
    assert!(exact_linked);
    Ok(())
}

fn assert_candidate_source_unknown(
    provenance: &SourceProvenance<'_>,
    graph: &CanonicalGraph<'_>,
    candidates: PulumiInventoryCandidates<'_>,
    scopes: &[PulumiProviderScope<'_>],
    expected: &ResourceKey,
) -> Result<(), Box<dyn Error>> {
    let mut visits = 0usize;
    let mut source_unknown_and_linked = false;
    visit_pulumi_matches_with_candidates(
        ArtifactFile {
            path: ARTIFACT_PATH,
            bytes: EXPORT,
        },
        REPOSITORY,
        REVISION,
        Some(provenance),
        PulumiMatchContext {
            graph,
            candidates,
            provider_scopes: scopes,
        },
        |(association, matched)| {
            visits += 1;
            source_unknown_and_linked = matches!(association,
                DeclarationAssociation::SourceUnknown { artifact_path, .. }
                    if artifact_path == ARTIFACT_PATH)
                && matches!(matched,
                    PulumiResourceMatch::Linked { inventory_resource, .. }
                        if inventory_resource == expected);
        },
    )?;
    assert_eq!(visits, 1);
    assert!(source_unknown_and_linked);
    Ok(())
}

fn assert_candidate_neighbor_is_unresolved(
    graph: &CanonicalGraph<'_>,
    candidates: PulumiInventoryCandidates<'_>,
    scopes: &[PulumiProviderScope<'_>],
) -> Result<(), Box<dyn Error>> {
    let neighbor_export = export(RESOURCE_TYPE, Some("bucket-10"))?;
    assert!(matches!(
        match_pulumi_export_with_candidates(&neighbor_export, graph, candidates, scopes)?
            .as_slice(),
        [PulumiResourceMatch::Unresolved { .. }]
    ));
    let mut visits = 0usize;
    let mut linked = false;
    visit_pulumi_matches_with_candidates(
        ArtifactFile {
            path: ARTIFACT_PATH,
            bytes: NEIGHBOR_EXPORT,
        },
        REPOSITORY,
        REVISION,
        None,
        PulumiMatchContext {
            graph,
            candidates,
            provider_scopes: scopes,
        },
        |(_, matched)| {
            visits += 1;
            linked = matches!(matched, PulumiResourceMatch::Linked { .. });
        },
    )?;
    assert_eq!(visits, 1);
    assert!(!linked);
    Ok(())
}

#[test]
fn pre_admission_candidates_require_exact_account_region_and_kind_through_both_entry_points()
-> Result<(), Box<dyn Error>> {
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = provider_scope(&provider, &account, &region);
    let [wrong_account, wrong_region, wrong_kind, exact, neighbor] = candidate_rows()?;
    let exact_source =
        parse_source_provenance(REPOSITORY, REVISION, ARTIFACT_PATH, SourceKind::Pulumi)?;
    let wrong_repository = parse_source_provenance(
        "https://example.com/other-inventory",
        REVISION,
        ARTIFACT_PATH,
        SourceKind::Pulumi,
    )?;
    let wrong_revision = parse_source_provenance(
        REPOSITORY,
        OTHER_REVISION,
        ARTIFACT_PATH,
        SourceKind::Pulumi,
    )?;
    with_graph("bucket-1", |graph| {
        for decoy in [wrong_account, wrong_region, wrong_kind] {
            assert_pre_admission_candidate_decoy(
                decoy,
                &exact,
                &neighbor,
                graph,
                &scopes,
                &exact_source,
            )?;
        }
        let rows = [exact.clone(), neighbor.clone()];
        let candidates = PulumiInventoryCandidates::from_pre_admission(&rows)?;
        assert_candidate_source_unknown(&wrong_repository, graph, candidates, &scopes, &exact)?;
        assert_candidate_source_unknown(&wrong_revision, graph, candidates, &scopes, &exact)
    })
}

#[test]
fn linked_then_unknown_export_emits_unresolved_then_recovers_without_stale_match()
-> Result<(), Box<dyn Error>> {
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = provider_scope(&provider, &account, &region);
    let provenance =
        parse_source_provenance(REPOSITORY, REVISION, ARTIFACT_PATH, SourceKind::Pulumi)?;
    with_graph("bucket-1", |graph| {
        assert_single_linked_consumer(EXPORT, &provenance, graph, &scopes)?;
        assert_single_unknown_consumer(UNKNOWN_EXPORT, &provenance, graph, &scopes)?;
        assert_single_linked_consumer(EXPORT, &provenance, graph, &scopes)
    })
}

fn assert_single_unknown_consumer(
    bytes: &[u8],
    provenance: &inventory_assessment::iac::git_source::SourceProvenance<'_>,
    graph: &CanonicalGraph<'_>,
    scopes: &[PulumiProviderScope<'_>],
) -> Result<(), Box<dyn Error>> {
    let mut visits = 0usize;
    let mut unresolved = false;
    visit_pulumi_matches(
        ArtifactFile {
            path: ARTIFACT_PATH,
            bytes,
        },
        REPOSITORY,
        REVISION,
        Some(provenance),
        graph,
        scopes,
        |(_, matched)| {
            visits += 1;
            unresolved = matches!(
                matched,
                PulumiResourceMatch::Unresolved {
                    reason: PulumiUnresolvedReason::UnknownId,
                    ..
                }
            );
        },
    )?;
    assert_eq!(visits, 1);
    assert!(unresolved);
    Ok(())
}

fn assert_single_linked_consumer(
    bytes: &[u8],
    provenance: &inventory_assessment::iac::git_source::SourceProvenance<'_>,
    graph: &CanonicalGraph<'_>,
    scopes: &[PulumiProviderScope<'_>],
) -> Result<(), Box<dyn Error>> {
    let mut visits = 0usize;
    let mut linked = false;
    visit_pulumi_matches(
        ArtifactFile {
            path: ARTIFACT_PATH,
            bytes,
        },
        REPOSITORY,
        REVISION,
        Some(provenance),
        graph,
        scopes,
        |(_, matched)| {
            visits += 1;
            linked = matches!(matched,
                PulumiResourceMatch::Linked { inventory_resource, .. }
                    if inventory_resource.id.as_str() == "bucket-1");
        },
    )?;
    assert_eq!(visits, 1);
    assert!(linked);
    Ok(())
}

#[test]
fn consumer_stops_at_first_visitor_failure() -> Result<(), Box<dyn Error>> {
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = provider_scope(&provider, &account, &region);
    with_graph("bucket-1", |graph| {
        let mut visits = 0usize;
        let result = try_visit_pulumi_matches_with(
            ArtifactFile {
                path: ARTIFACT_PATH,
                bytes: MULTI_EXPORT,
            },
            REPOSITORY,
            REVISION,
            None,
            graph,
            &scopes,
            |_| {
                visits += 1;
                Err("consumer stopped")
            },
        );
        assert!(matches!(
            result,
            Err(PulumiAssociationError::Visitor("consumer stopped"))
        ));
        assert_eq!(visits, 1);
        Ok(())
    })
}

#[test]
fn unknown_adjacent_and_incompatible_ids_are_unresolved() -> Result<(), Box<dyn Error>> {
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = provider_scope(&provider, &account, &region);
    with_graph("bucket-1", |graph| {
        for (resource_type, id, reason) in [
            (RESOURCE_TYPE, "bucket-2", PulumiUnresolvedReason::UnknownId),
            (
                RESOURCE_TYPE,
                "bucket-10",
                PulumiUnresolvedReason::UnknownId,
            ),
            (
                "aws:ec2/instance:Instance",
                "bucket-1",
                PulumiUnresolvedReason::TypeMismatch,
            ),
        ] {
            let parsed = export(resource_type, Some(id))?;
            assert!(
                matches!(match_pulumi_export(&parsed, graph, &scopes)?.as_slice(),
                [PulumiResourceMatch::Unresolved { reason: actual, .. }]
                    if *actual == reason)
            );
        }
        Ok(())
    })
}

#[test]
fn duplicate_physical_id_across_kinds_uses_provider_type() -> Result<(), Box<dyn Error>> {
    let parsed = export("aws:ec2/instance:Instance", Some("bucket-1"))?;
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = provider_scope(&provider, &account, &region);
    support::with_cross_kind_graph(|graph| {
        let linked = match_pulumi_export(&parsed, graph, &scopes)?;
        let [
            PulumiResourceMatch::Linked {
                inventory_resource, ..
            },
        ] = linked.as_slice()
        else {
            return Err("expected exact instance match".into());
        };
        assert_eq!(inventory_resource.kind.as_str(), "aws::ec2::Instance");
        let ambiguous_type = export("aws:storage/Volume:Volume", Some("bucket-1"))?;
        assert!(matches!(
            match_pulumi_export(&ambiguous_type, graph, &scopes)?.as_slice(),
            [PulumiResourceMatch::Unresolved {
                reason: PulumiUnresolvedReason::TypeMismatch,
                ..
            }]
        ));
        Ok(())
    })
}

#[test]
fn duplicate_canonical_identity_is_rejected_before_matching() -> Result<(), Box<dyn Error>> {
    let duplicate = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: inventory_core::inventory::Kind::parse(KIND)?,
        id: inventory_core::inventory::ResourceId::parse("bucket-1")?,
    };
    let nodes = [duplicate.clone(), duplicate];
    let edges = [];
    let evidence = [];
    assert!(matches!(
        CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &edges,
            evidence: &evidence,
        }),
        Err(inventory_assessment::maps::graph::GraphError::DuplicateNodeId(_))
    ));
    Ok(())
}

#[test]
fn pre_admission_duplicate_identity_is_unresolved_without_weakening_graph_uniqueness()
-> Result<(), Box<dyn Error>> {
    let parsed = parse_pulumi_export(EXPORT)?;
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = provider_scope(&provider, &account, &region);
    let duplicate =
        Endpoint::new(account.as_str(), region.as_str(), KIND, "bucket-1")?.resource_key()?;
    let candidate_rows: [ResourceKey; 2] = [duplicate.clone(), duplicate.clone()];
    let candidates = PulumiInventoryCandidates::from_pre_admission(&candidate_rows)?;
    let unique_rows = [duplicate];
    let unique_candidates = PulumiInventoryCandidates::from_pre_admission(&unique_rows)?;
    with_graph("bucket-1", |graph| {
        assert!(matches!(
            match_pulumi_export_with_candidates(&parsed, graph, candidates, &scopes)?.as_slice(),
            [PulumiResourceMatch::Unresolved {
                reason: PulumiUnresolvedReason::AmbiguousInventoryIdentity,
                ..
            }]
        ));
        assert!(matches!(
            match_pulumi_export(&parsed, graph, &scopes)?.as_slice(),
            [PulumiResourceMatch::Linked { inventory_resource, .. }]
                if inventory_resource.id.as_str() == "bucket-1"
        ));
        assert!(matches!(
            match_pulumi_export_with_candidates(&parsed, graph, unique_candidates, &scopes)?.as_slice(),
            [PulumiResourceMatch::Linked { inventory_resource, .. }]
                if inventory_resource.id.as_str() == "bucket-1"
        ));
        let mut consumer_observed_ambiguity = false;
        visit_pulumi_matches_with_candidates(
            ArtifactFile {
                path: ARTIFACT_PATH,
                bytes: EXPORT,
            },
            REPOSITORY,
            REVISION,
            None,
            PulumiMatchContext {
                graph,
                candidates,
                provider_scopes: &scopes,
            },
            |(_, matched)| {
                consumer_observed_ambiguity = matches!(
                    matched,
                    PulumiResourceMatch::Unresolved {
                        reason: PulumiUnresolvedReason::AmbiguousInventoryIdentity,
                        ..
                    }
                );
            },
        )?;
        assert!(consumer_observed_ambiguity);
        Ok(())
    })
}

#[test]
fn pre_admission_candidate_on_partial_graph_cannot_publish_without_exact_verified_edges()
-> Result<(), Box<dyn Error>> {
    let absent = export(RESOURCE_TYPE, Some("not-observed"))?;
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = provider_scope(&provider, &account, &region);
    let absent_key =
        Endpoint::new(account.as_str(), region.as_str(), KIND, "not-observed")?.resource_key()?;
    let candidate_rows = [absent_key];
    let candidates = PulumiInventoryCandidates::from_pre_admission(&candidate_rows)?;
    with_partial_graph("bucket-1", |graph| {
        assert!(matches!(
            match_pulumi_export_with_candidates(&absent, graph, candidates, &scopes)?.as_slice(),
            [PulumiResourceMatch::Unresolved {
                reason: PulumiUnresolvedReason::UnverifiedEvidence,
                ..
            }]
        ));
        Ok(())
    })
}

#[test]
fn partial_graph_without_candidate_remains_incomplete_not_negative() -> Result<(), Box<dyn Error>> {
    let absent = export(RESOURCE_TYPE, Some("not-observed"))?;
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = provider_scope(&provider, &account, &region);
    let empty_rows: [ResourceKey; 0] = [];
    let candidates = PulumiInventoryCandidates::from_pre_admission(&empty_rows)?;
    with_partial_graph("bucket-1", |graph| {
        assert!(matches!(
            match_pulumi_export_with_candidates(&absent, graph, candidates, &scopes)?.as_slice(),
            [PulumiResourceMatch::Unresolved {
                reason: PulumiUnresolvedReason::IncompleteInventory,
                ..
            }]
        ));
        Ok(())
    })
}

#[test]
fn same_physical_id_across_regions_requires_provider_scope() -> Result<(), Box<dyn Error>> {
    let parsed = parse_pulumi_export(EXPORT)?;
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let east = Region::parse("us-east-1")?;
    let east_scope = provider_scope(&provider, &account, &east);
    support::with_cross_scope_graph(|graph| {
        let east_match = match_pulumi_export(&parsed, graph, &east_scope)?;
        let [
            PulumiResourceMatch::Linked {
                inventory_resource, ..
            },
        ] = east_match.as_slice()
        else {
            return Err("expected exact east-region match".into());
        };
        assert_eq!(inventory_resource.region.as_str(), "us-east-1");
        let west = Region::parse("us-west-2")?;
        let west_scope = provider_scope(&provider, &account, &west);
        let west_match = match_pulumi_export(&parsed, graph, &west_scope)?;
        let [
            PulumiResourceMatch::Linked {
                inventory_resource: next_inventory_resource,
                ..
            },
        ] = west_match.as_slice()
        else {
            return Err("expected exact west-region match".into());
        };
        assert_eq!(next_inventory_resource.region.as_str(), "us-west-2");
        Ok(())
    })
}

#[test]
fn same_physical_id_across_accounts_requires_provider_scope() -> Result<(), Box<dyn Error>> {
    let parsed = parse_pulumi_export(EXPORT)?;
    let provider = provider_reference()?;
    let region = Region::parse("us-east-1")?;
    let first_account = AccountId::parse("123456789012")?;
    let first_scope = provider_scope(&provider, &first_account, &region);
    support::with_cross_account_graph(|graph| {
        let first_match = match_pulumi_export(&parsed, graph, &first_scope)?;
        let [
            PulumiResourceMatch::Linked {
                inventory_resource, ..
            },
        ] = first_match.as_slice()
        else {
            return Err("expected exact first-account match".into());
        };
        assert_eq!(inventory_resource.account.as_str(), "123456789012");
        let second_account = AccountId::parse("210987654321")?;
        let second_scope = provider_scope(&provider, &second_account, &region);
        let second_match = match_pulumi_export(&parsed, graph, &second_scope)?;
        let [
            PulumiResourceMatch::Linked {
                inventory_resource: next_inventory_resource,
                ..
            },
        ] = second_match.as_slice()
        else {
            return Err("expected exact second-account match".into());
        };
        assert_eq!(next_inventory_resource.account.as_str(), "210987654321");
        Ok(())
    })
}

#[test]
fn account_and_region_are_explicit_provider_scope() -> Result<(), Box<dyn Error>> {
    let parsed = parse_pulumi_export(EXPORT)?;
    let provider = provider_reference()?;
    let foreign_account = AccountId::parse("210987654321")?;
    let east = Region::parse("us-east-1")?;
    let account_scope = provider_scope(&provider, &foreign_account, &east);
    with_graph("bucket-1", |graph| {
        assert!(matches!(
            match_pulumi_export(&parsed, graph, &account_scope)?.as_slice(),
            [PulumiResourceMatch::Unresolved {
                reason: PulumiUnresolvedReason::UnknownId,
                ..
            }]
        ));
        let account = AccountId::parse("123456789012")?;
        let foreign_region = Region::parse("us-west-2")?;
        let region_scope = provider_scope(&provider, &account, &foreign_region);
        assert!(matches!(
            match_pulumi_export(&parsed, graph, &region_scope)?.as_slice(),
            [PulumiResourceMatch::Unresolved {
                reason: PulumiUnresolvedReason::UnknownId,
                ..
            }]
        ));
        Ok(())
    })
}

#[test]
fn partial_snapshot_retains_linked_observation_and_marks_missing_as_incomplete()
-> Result<(), Box<dyn Error>> {
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = provider_scope(&provider, &account, &region);
    with_partial_graph("bucket-1", |graph| {
        let exact = parse_pulumi_export(EXPORT)?;
        assert!(
            matches!(match_pulumi_export(&exact, graph, &scopes)?.as_slice(),
            [PulumiResourceMatch::Linked { inventory_resource, .. }]
                if inventory_resource.id.as_str() == "bucket-1")
        );
        let absent = export(RESOURCE_TYPE, Some("not-observed"))?;
        assert!(matches!(
            match_pulumi_export(&absent, graph, &scopes)?.as_slice(),
            [PulumiResourceMatch::Unresolved {
                reason: PulumiUnresolvedReason::IncompleteInventory,
                ..
            }]
        ));
        let wrong_kind = export("aws:ec2/instance:Instance", Some("bucket-1"))?;
        assert!(matches!(
            match_pulumi_export(&wrong_kind, graph, &scopes)?.as_slice(),
            [PulumiResourceMatch::Unresolved {
                reason: PulumiUnresolvedReason::IncompleteInventory,
                ..
            }]
        ));
        Ok(())
    })
}

#[test]
fn provider_reference_with_conflicting_scopes_is_ambiguous() -> Result<(), Box<dyn Error>> {
    let parsed = parse_pulumi_export(EXPORT)?;
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let east = Region::parse("us-east-1")?;
    let west = Region::parse("us-west-2")?;
    let scopes = [
        PulumiProviderScope {
            provider: &provider,
            account: &account,
            region: &east,
        },
        PulumiProviderScope {
            provider: &provider,
            account: &account,
            region: &west,
        },
    ];
    with_graph("bucket-1", |graph| {
        assert!(matches!(
            match_pulumi_export(&parsed, graph, &scopes)?.as_slice(),
            [PulumiResourceMatch::Unresolved {
                reason: PulumiUnresolvedReason::AmbiguousProviderScope,
                ..
            }]
        ));
        Ok(())
    })
}

#[test]
fn unverified_edge_never_becomes_a_successful_match() -> Result<(), Box<dyn Error>> {
    let parsed = parse_pulumi_export(EXPORT)?;
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = provider_scope(&provider, &account, &region);
    with_unverified_graph("bucket-1", |graph| {
        assert!(matches!(
            match_pulumi_export(&parsed, graph, &scopes)?.as_slice(),
            [PulumiResourceMatch::Unresolved {
                reason: PulumiUnresolvedReason::UnverifiedEvidence,
                ..
            }]
        ));
        Ok(())
    })
}

#[test]
fn non_cloud_component_without_provider_id_is_retained() -> Result<(), Box<dyn Error>> {
    let component = parse_pulumi_export(
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::Group::component","type":"Group","custom":false}]}}"#,
    )?;
    with_graph("bucket-1", |graph| {
        let matches = match_pulumi_export(&component, graph, &[])?;
        assert!(matches!(matches.as_slice(),
            [PulumiResourceMatch::NonCloud { declaration }]
                if declaration.resource_type() == "Group" && declaration.id().is_none()));
        Ok(())
    })
}

#[test]
fn aws_declaration_without_provider_or_scope_is_retained_as_unresolved()
-> Result<(), Box<dyn Error>> {
    let missing_provider = parse_pulumi_export(
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","custom":true,"id":"bucket-1"}]}}"#,
    )?;
    let configured = parse_pulumi_export(EXPORT)?;
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = provider_scope(&provider, &account, &region);
    with_graph("bucket-1", |graph| {
        assert!(matches!(
            match_pulumi_export(&missing_provider, graph, &scopes)?.as_slice(),
            [PulumiResourceMatch::Unresolved {
                reason: PulumiUnresolvedReason::MissingProvider,
                ..
            }]
        ));
        assert!(matches!(
            match_pulumi_export(&configured, graph, &[])?.as_slice(),
            [PulumiResourceMatch::Unresolved {
                reason: PulumiUnresolvedReason::MissingProviderScope,
                ..
            }]
        ));
        Ok(())
    })
}

#[test]
fn aws_provider_pseudo_resource_is_retained_as_non_cloud_even_with_inventory_lookalike_id()
-> Result<(), Box<dyn Error>> {
    let provider_resource = parse_pulumi_export(
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::pulumi:providers:aws::west","type":"pulumi:providers:aws","id":"bucket-1"},{"urn":"urn:pulumi:dev::proj::pulumi:providers:aws::east","type":"pulumi:providers:aws"}]}}"#,
    )?;
    with_graph("bucket-1", |graph| {
        let matches = match_pulumi_export(&provider_resource, graph, &[])?;
        assert!(matches!(matches.as_slice(),
            [PulumiResourceMatch::NonCloud { declaration: with_id },
             PulumiResourceMatch::NonCloud { declaration: without_id }]
                if with_id.resource_type() == "pulumi:providers:aws"
                    && with_id.id() == Some("bucket-1")
                    && without_id.resource_type() == "pulumi:providers:aws"
                    && without_id.id().is_none()));
        Ok(())
    })
}

#[test]
fn aws_resource_without_id_is_retained_as_unresolved() -> Result<(), Box<dyn Error>> {
    let parsed = export(RESOURCE_TYPE, None)?;
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = provider_scope(&provider, &account, &region);
    with_graph("bucket-1", |graph| {
        assert!(matches!(
            match_pulumi_export(&parsed, graph, &scopes)?.as_slice(),
            [PulumiResourceMatch::Unresolved {
                reason: PulumiUnresolvedReason::MissingId,
                ..
            }]
        ));
        Ok(())
    })
}

proptest::proptest! {
    #[test]
    fn exact_physical_id_matching_rejects_variable_adjacent_suffix(suffix in 0u8..=8) {
        let expected = format!("bucket-{suffix}");
        let adjacent = format!("bucket-{}", suffix.saturating_add(1));
        let parsed = export(RESOURCE_TYPE, Some(&expected))
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        let provider = provider_reference()
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        let account = AccountId::parse("123456789012")
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        let region = Region::parse("us-east-1")
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        let scopes = provider_scope(&provider, &account, &region);
        let result = with_graph(&expected, |graph| {
            let exact = match_pulumi_export(&parsed, graph, &scopes)?;
            let linked = matches!(exact.as_slice(),
                [PulumiResourceMatch::Linked { inventory_resource, .. }]
                    if inventory_resource.id.as_str() == expected);
            let other = export(RESOURCE_TYPE, Some(&adjacent))?;
            let rejected = match_pulumi_export(&other, graph, &scopes)?;
            let unknown = matches!(rejected.as_slice(),
                [PulumiResourceMatch::Unresolved {
                    reason: PulumiUnresolvedReason::UnknownId,
                    ..
                }]);
            Ok((linked, unknown))
        }).map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        proptest::prop_assert!(result.0);
        proptest::prop_assert!(result.1);

    }
}

#[test]
fn provider_type_links_cloudformation_cased_inventory_kind() -> Result<(), Box<dyn Error>> {
    let parsed = parse_pulumi_export(EXPORT)?;
    let provider = provider_reference()?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = provider_scope(&provider, &account, &region);
    support::with_verified_graph_of_kind(
        "AWS::S3::Bucket",
        "bucket-1",
        SnapshotCoverage::Complete,
        |graph| {
            let matches = match_pulumi_export(&parsed, graph, &scopes)?;
            if matches!(
                matches.as_slice(),
                [PulumiResourceMatch::Linked { inventory_resource, .. }]
                    if inventory_resource.id.as_str() == "bucket-1"
                        && inventory_resource.kind.as_str() == "AWS::S3::Bucket"
            ) {
                Ok(())
            } else {
                Err(format!("unexpected matches: {matches:?}").into())
            }
        },
    )
}
