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

use inventory_assessment::iac::cdk_assembly::ArtifactFile;
use inventory_assessment::iac::git_source::{SourceKey, SourceKind, parse_source_provenance};
use inventory_assessment::iac::pulumi_export::{PulumiError, PulumiProviderReference};
use inventory_assessment::iac::pulumi_ingest::{
    PulumiArtifactEvidence, PulumiExportEvidence, PulumiImportMatch, PulumiImportOutcome,
    PulumiImportPublication, PulumiIngestError,
};
use inventory_assessment::iac::pulumi_matching::PulumiProviderScope;
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope,
};
use inventory_assessment::snapshot::s06::{
    AuthorityScope, AuthoritySnapshot, RecordOutcome, ResourceScope, SweepEvidence, SweepOutcome,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{
    AccountId, EdgeSource, Kind, Observation, Region, ResourceId, ResourceKey, ScopeOutcome,
};
use inventory_core::record::{Exclusions, ValueRef, scalar_record};
use sha2::{Digest, Sha256};
use std::error::Error;

const REPOSITORY: &str = "https://example.com/iac";
const REVISION: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const PATH: &str = "stacks/dev.export.json";
const VALID: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","id":"bucket-1","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","inputs":{"secret":"private-secret-value"}}]}}"#;
const VALID_WITH_COMPONENT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","id":"bucket-1","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id"},{"urn":"urn:pulumi:dev::proj::Group::component","type":"Group","custom":false}]}}"#;
const INVALID: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"broken"}]}}"#;

fn graph() -> Result<CanonicalGraph<'static>, Box<dyn Error>> {
    CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &[],
        evidence: &[],
    })
    .map_err(Into::into)
}

fn source()
-> Result<inventory_assessment::iac::git_source::SourceProvenance<'static>, Box<dyn Error>> {
    parse_source_provenance(REPOSITORY, REVISION, PATH, SourceKind::Pulumi).map_err(Into::into)
}

fn evidence<'a>(
    bytes: &'a [u8],
    identity: SourceKey<'a>,
    provenance: &'a inventory_assessment::iac::git_source::SourceProvenance<'a>,
) -> PulumiExportEvidence<'a, 'a> {
    PulumiExportEvidence::Supplied(PulumiArtifactEvidence {
        file: ArtifactFile { path: PATH, bytes },
        source: identity,
        provenance: Some(provenance),
    })
}

#[test]
fn public_projection_rejects_malformed_replacement_and_recovers() -> Result<(), Box<dyn Error>> {
    let provenance = source()?;
    let key = provenance.key();
    let graph = graph()?;
    let mut publication = PulumiImportPublication::default();
    publication.replace(evidence(VALID, key, &provenance), &graph, &[]);
    let PulumiImportOutcome::Complete(import) = publication.outcome() else {
        return Err("valid Pulumi source did not reach complete public projection".into());
    };
    assert_eq!(import.source(), key);
    assert_eq!(import.coverage(), ScopeOutcome::Complete);
    assert_eq!(import.export().resources().len(), 1);
    assert!(!format!("{:?}", import.export()).contains("private-secret-value"));

    publication.replace(evidence(INVALID, key, &provenance), &graph, &[]);
    assert_eq!(publication.outcome().coverage(), ScopeOutcome::Failed);
    assert!(matches!(
        publication.outcome(),
        PulumiImportOutcome::Failed(PulumiIngestError::Export(PulumiError::InvalidUrn))
    ));

    publication.replace(evidence(VALID, key, &provenance), &graph, &[]);
    let PulumiImportOutcome::Complete(complete_import) = publication.outcome() else {
        return Err("valid Pulumi source did not recover after malformed replacement".into());
    };
    assert_eq!(complete_import.source(), key);
    assert_eq!(complete_import.export().resources().len(), 1);
    Ok(())
}

fn linked_component_projection(
    outcome: &PulumiImportOutcome<'_, '_, '_>,
    target: &ResourceKey,
    source: SourceKey<'_>,
) -> bool {
    let PulumiImportOutcome::Complete(import) = outcome else {
        return false;
    };
    import.source() == source
        && import.coverage() == ScopeOutcome::Complete
        && import.export().resources().len() == 2
        && matches!(import.matches().first(), Some(PulumiImportMatch::Linked {
            declaration_index: 0,
            inventory_resource,
            ..
        }) if *inventory_resource == target)
        && matches!(
            import.matches().get(1),
            Some(PulumiImportMatch::NonCloud {
                declaration_index: 1,
            })
        )
        && import.declaration(1).is_some_and(|declaration| {
            declaration.urn().as_str() == "urn:pulumi:dev::proj::Group::component"
                && declaration.provider().is_none()
        })
}

#[test]
fn public_link_clears_on_invalid_replacement_recovers_and_keeps_components_noncloud()
-> Result<(), Box<dyn Error>> {
    with_verified_graph(|graph, target| {
        let provenance = parse_source_provenance(
            REPOSITORY,
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            PATH,
            SourceKind::Pulumi,
        )?;
        let key = provenance.key();
        let provider = PulumiProviderReference::parse(
            "urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id",
        )?;
        let account = AccountId::parse("123456789012")?;
        let region = Region::parse("us-east-1")?;
        let scopes = [PulumiProviderScope {
            provider: &provider,
            account: &account,
            region: &region,
        }];
        let mut publication = PulumiImportPublication::default();
        publication.replace(
            evidence(VALID_WITH_COMPONENT, key, &provenance),
            graph,
            &scopes,
        );
        assert!(linked_component_projection(
            publication.outcome(),
            target,
            key
        ));

        publication.replace(evidence(INVALID, key, &provenance), graph, &scopes);
        assert_eq!(publication.outcome().coverage(), ScopeOutcome::Failed);
        assert!(matches!(
            publication.outcome(),
            PulumiImportOutcome::Failed(PulumiIngestError::Export(PulumiError::InvalidUrn))
        ));

        publication.replace(
            evidence(VALID_WITH_COMPONENT, key, &provenance),
            graph,
            &scopes,
        );
        assert!(linked_component_projection(
            publication.outcome(),
            target,
            key
        ));
        Ok::<(), Box<dyn Error>>(())
    })
}

#[test]
fn no_artifact_is_unobserved_and_wrong_source_identity_is_failed() -> Result<(), Box<dyn Error>> {
    let graph = graph()?;
    let absent = PulumiImportPublication::default();
    assert_eq!(absent.outcome().coverage(), ScopeOutcome::Unobserved);

    let provenance = source()?;
    let wrong_key = SourceKey {
        path: "stacks/other.export.json",
        ..provenance.key()
    };
    let mut publication = PulumiImportPublication::default();
    publication.replace(evidence(VALID, wrong_key, &provenance), &graph, &[]);
    assert_eq!(publication.outcome().coverage(), ScopeOutcome::Failed);
    assert!(matches!(
        publication.outcome(),
        PulumiImportOutcome::Failed(PulumiIngestError::ArtifactIdentityMismatch)
    ));
    Ok(())
}

#[test]
fn verified_pulumi_identity_reaches_public_consumer_boundary() -> Result<(), Box<dyn Error>> {
    let linked = with_verified_graph(|graph, target| {
        let provenance = parse_source_provenance(
            REPOSITORY,
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            PATH,
            SourceKind::Pulumi,
        )?;
        let provider = PulumiProviderReference::parse(
            "urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id",
        )?;
        let account = AccountId::parse("123456789012")?;
        let region = Region::parse("us-east-1")?;
        let scope = PulumiProviderScope {
            provider: &provider,
            account: &account,
            region: &region,
        };
        let mut publication = PulumiImportPublication::default();
        publication.replace(
            evidence(VALID, provenance.key(), &provenance),
            graph,
            &[scope],
        );
        Ok::<bool, Box<dyn Error>>(matches!(
            publication.outcome(),
            PulumiImportOutcome::Complete(import)
                if matches!(import.matches().first(), Some(PulumiImportMatch::Linked {
                    declaration_index: 0,
                    inventory_resource,
                    ..
                }) if *inventory_resource == target)
        ))
    })?;
    assert!(linked);
    Ok(())
}

fn with_verified_graph<R>(
    visit: impl FnOnce(&CanonicalGraph<'_>, &ResourceKey) -> Result<R, Box<dyn Error>>,
) -> Result<R, Box<dyn Error>> {
    let target = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::s3::Bucket")?,
        id: ResourceId::parse("bucket-1")?,
    };
    let owner = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::Instance")?,
        id: ResourceId::parse("instance-1")?,
    };
    let owner_observation = Observation::new(
        owner.clone(),
        scalar_record(ValueRef::Text("owner"))?,
        &Exclusions::none(),
        None,
    )?;
    let target_observation = Observation::new(
        target.clone(),
        scalar_record(ValueRef::Text("bucket-1"))?,
        &Exclusions::none(),
        None,
    )?;
    let entries = [
        EndpointEvidence::new(&owner_observation, &[]),
        EndpointEvidence::new(&target_observation, &[]),
    ];
    let (directory, file) = committed_census(&entries)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let reference = Reference::new(
        &ReferenceScope::new("123456789012", "us-east-1", "aws::s3::Bucket"),
        RelationTargetMode::CanonicalId,
        &[],
        "bucket-1",
        &["aws::s3::Bucket"],
    )?;
    let edge = ReferenceOutcome::resolved_with_evidence(
        Endpoint::new(
            "123456789012",
            "us-east-1",
            "aws::ec2::Instance",
            "instance-1",
        )?,
        &ReferenceRelation::new("owns", EdgeSource::ReviewedRule),
        reference,
        Endpoint::new("123456789012", "us-east-1", "aws::s3::Bucket", "bucket-1")?,
        &(&census, &["captured-edge", "physical-id"]),
    )?;
    assert!(edge.edge().is_some());
    let nodes = [owner, target.clone()];
    let edges = [edge];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    })?;
    visit(&graph, &target)
}

fn committed_census(
    entries: &[EndpointEvidence<'_>],
) -> Result<(SectionDirectory, Vec<u8>), Box<dyn Error>> {
    const HEADER_SIZE: usize = 256;
    let mut file = vec![0; HEADER_SIZE];
    EndpointEvidenceSet::encode_records(
        entries,
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut file),
    )?;
    let records = frame(
        SectionKind::Records,
        u32::try_from(entries.len())?,
        HEADER_SIZE,
        &file,
    )?;
    let authority = complete_live_authority(u32::try_from(entries.len())?);
    let offset = file.len();
    file.extend_from_slice(&authority.encode()?);
    let resolved_authority = frame(SectionKind::Authority, 1, offset, &file)?;
    let directory = SectionDirectory::build(
        (1_u8 << SectionKind::Records as u8) | (1_u8 << SectionKind::Authority as u8),
        vec![records, resolved_authority],
        u64::try_from(file.len())?,
    )?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or("snapshot header exceeds its reserved prefix")?
        .copy_from_slice(&header);
    Ok((directory, file))
}

fn complete_live_authority(resource_count: u32) -> AuthoritySnapshot<'static> {
    let sweeps = [("seen", 1), ("miss1", 2), ("miss2", 3)]
        .into_iter()
        .map(|(sweep_id, sequence)| SweepOutcome {
            sweep_id,
            sequence,
            outcome: RecordOutcome::Complete,
            authority_complete: true,
            selected_prefixes: vec!["arn:aws:"],
            generation: 1,
            authority_generation: 1,
        })
        .collect();
    let retirement_members = (0..resource_count)
        .map(|resource| ResourceScope {
            scope: 0,
            resource,
            last_seen: 1,
            evidence: SweepEvidence {
                observed_sweep: "miss2",
                completed_sweeps: Vec::new(),
                missing_complete: 0,
            },
            edge_retirement: None,
            parent_identity: None,
        })
        .collect();
    AuthoritySnapshot {
        resource_count,
        scopes: vec![AuthorityScope {
            key: b"\0\0\0\x0c123456789012\0\0\0\x09us-east-1\0\0\0\x03ec2\0\0\0\x11DescribeInstances\0",
            sweeps,
            members: Vec::new(),
            retired_members: Vec::new(),
        }],
        parent_links: Vec::new(),
        retirement_members,
    }
}

fn frame(
    kind: SectionKind,
    count: u32,
    offset: usize,
    file: &[u8],
) -> Result<SectionFrame, Box<dyn Error>> {
    let bytes = file
        .get(offset..)
        .ok_or("snapshot section offset exceeds file")?;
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
