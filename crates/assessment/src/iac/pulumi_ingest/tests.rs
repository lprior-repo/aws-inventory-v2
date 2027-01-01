use super::{
    PulumiArtifactEvidence, PulumiExportEvidence, PulumiImportMatch, PulumiImportOutcome,
    PulumiImportPublication, PulumiIngestError, PulumiUnresolvedReason,
};
use crate::iac::cdk_assembly::ArtifactFile;
use crate::iac::git_source::{SourceKey, SourceKind, parse_source_provenance};
use crate::iac::pulumi_export::{PulumiError, PulumiProviderReference};
use crate::iac::pulumi_matching::PulumiProviderScope;
use crate::iac::source_association::{DeclarationAssociation, visit_pulumi_associations};
use crate::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey, ScopeOutcome};
use std::error::Error;

const REPOSITORY: &str = "https://example.com/iac";
const REVISION: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const PATH: &str = "stacks/dev.export.json";
const SECRET: &str = "private-secret-value";
const EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","id":"bucket-1","provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","inputs":{"secret":"private-secret-value"}},{"urn":"urn:pulumi:dev::proj::Group::component","type":"Group","custom":false}]}}"#;
const MALFORMED: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"unterminated"}]}"#;

fn complete_graph() -> Result<CanonicalGraph<'static>, Box<dyn Error>> {
    CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &[],
        evidence: &[],
    })
    .map_err(Into::into)
}

fn partial_graph() -> Result<CanonicalGraph<'static>, Box<dyn Error>> {
    CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &[],
        edges: &[],
        evidence: &[],
    })
    .map_err(Into::into)
}

fn provenance() -> Result<crate::iac::git_source::SourceProvenance<'static>, Box<dyn Error>> {
    parse_source_provenance(REPOSITORY, REVISION, PATH, SourceKind::Pulumi).map_err(Into::into)
}

fn evidence<'a>(
    bytes: &'a [u8],
    source: SourceKey<'a>,
    provenance: Option<&'a crate::iac::git_source::SourceProvenance<'a>>,
) -> PulumiExportEvidence<'a, 'a> {
    PulumiExportEvidence::Supplied(PulumiArtifactEvidence {
        file: ArtifactFile { path: PATH, bytes },
        source,
        provenance,
    })
}

#[test]
fn valid_export_projects_redacted_declarations_and_exact_source_associations()
-> Result<(), Box<dyn Error>> {
    let provenance = provenance()?;
    let source = provenance.key();
    let graph = complete_graph()?;
    let mut publication = PulumiImportPublication::default();
    publication.replace(evidence(EXPORT, source, Some(&provenance)), &graph, &[]);

    let PulumiImportOutcome::Complete(import) = publication.outcome() else {
        return Err("valid supplied Pulumi export was not completely ingested".into());
    };
    assert_eq!(import.coverage(), ScopeOutcome::Complete);
    assert_eq!(import.source(), source);
    assert_eq!(import.artifact_file().bytes, EXPORT);
    assert!(std::str::from_utf8(EXPORT).is_ok_and(|text| text.contains(SECRET)));
    assert_eq!(import.export().resources().len(), 2);
    assert_eq!(import.matches().len(), 2);
    assert!(matches!(
        import.matches().first(),
        Some(PulumiImportMatch::Unresolved {
            declaration_index: 0,
            ..
        })
    ));
    assert!(matches!(
        import.matches().get(1),
        Some(PulumiImportMatch::NonCloud {
            declaration_index: 1
        })
    ));
    let bucket = import.declaration(0).ok_or("missing first declaration")?;
    assert_eq!(
        bucket.urn().as_str(),
        "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket"
    );
    assert_eq!(bucket.id(), Some("bucket-1"));
    assert_eq!(
        bucket.provider().map(|provider| provider.as_str()),
        Some("urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id")
    );
    assert!(!format!("{:?}", import.export()).contains(SECRET));

    let mut linked = 0;
    let mut expected_urns_linked = 0;
    import.visit_source_associations(|association| {
        let DeclarationAssociation::SourceLinked(source_linked_association) = association else {
            return;
        };
        assert_eq!(source_linked_association.source(), source);
        assert_eq!(source_linked_association.kind(), SourceKind::Pulumi);
        expected_urns_linked += usize::from(matches!(
            source_linked_association.declaration().urn().as_str(),
            "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket"
                | "urn:pulumi:dev::proj::Group::component"
        ));
        linked += 1;
    });
    assert_eq!(linked, 2);
    assert_eq!(expected_urns_linked, 2);
    Ok(())
}

#[test]
fn complete_inventory_matching_does_not_promote_unverified_edges() -> Result<(), Box<dyn Error>> {
    const REVISION_TEXT: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let target = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::s3::Bucket")?,
        id: ResourceId::parse("bucket-1")?,
    };
    let nodes = [target];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    })?;
    let provenance = parse_source_provenance(REPOSITORY, REVISION_TEXT, PATH, SourceKind::Pulumi)?;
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
    let outcome = super::ingest_pulumi_export(
        evidence(EXPORT, provenance.key(), Some(&provenance)),
        &graph,
        &[scope],
    );
    let PulumiImportOutcome::Complete(import) = outcome else {
        return Err("valid Pulumi export did not retain complete artifact coverage".into());
    };
    assert!(matches!(
        import.matches().first(),
        Some(PulumiImportMatch::Unresolved {
            declaration_index: 0,
            reason: super::PulumiUnresolvedReason::UnverifiedEvidence,
        })
    ));
    assert!(matches!(
        import.matches().get(1),
        Some(PulumiImportMatch::NonCloud {
            declaration_index: 1
        })
    ));
    Ok(())
}

#[test]
fn partial_inventory_keeps_unmatched_resources_nondefinitive() -> Result<(), Box<dyn Error>> {
    let provenance = provenance()?;
    let graph = partial_graph()?;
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
    let result = super::ingest_pulumi_export(
        evidence(EXPORT, provenance.key(), Some(&provenance)),
        &graph,
        &[scope],
    );
    let PulumiImportOutcome::Partial(import) = result else {
        return Err("partial inventory was not retained as partial source coverage".into());
    };
    assert_eq!(import.coverage(), ScopeOutcome::Partial);
    assert!(matches!(
        import.matches().first(),
        Some(PulumiImportMatch::Unresolved {
            declaration_index: 0,
            reason: PulumiUnresolvedReason::IncompleteInventory,
        })
    ));
    assert!(matches!(
        import.matches().get(1),
        Some(PulumiImportMatch::NonCloud {
            declaration_index: 1
        })
    ));
    Ok(())
}

#[test]
fn malformed_replacement_clears_valid_publication_and_valid_input_recovers()
-> Result<(), Box<dyn Error>> {
    let provenance = provenance()?;
    let source = provenance.key();
    let graph = complete_graph()?;
    let mut publication = PulumiImportPublication::default();

    publication.replace(evidence(EXPORT, source, Some(&provenance)), &graph, &[]);
    assert_eq!(publication.outcome().coverage(), ScopeOutcome::Complete);

    publication.replace(evidence(MALFORMED, source, Some(&provenance)), &graph, &[]);
    assert_eq!(publication.outcome().coverage(), ScopeOutcome::Failed);
    assert!(matches!(
        publication.outcome(),
        PulumiImportOutcome::Failed(PulumiIngestError::Export(PulumiError::MalformedExport))
    ));

    publication.replace(evidence(EXPORT, source, Some(&provenance)), &graph, &[]);
    let PulumiImportOutcome::Complete(import) = publication.outcome() else {
        return Err("valid Pulumi export did not recover after malformed artifact".into());
    };
    assert_eq!(import.export().resources().len(), 2);
    assert_eq!(import.source(), source);
    Ok(())
}

#[test]
fn absent_and_failed_read_are_neither_successful_nor_empty_exports() -> Result<(), Box<dyn Error>> {
    let graph = complete_graph()?;
    let absent = PulumiImportPublication::default();
    assert_eq!(absent.outcome().coverage(), ScopeOutcome::Unobserved);

    let mut publication = PulumiImportPublication::default();
    publication.replace(PulumiExportEvidence::ReadFailed, &graph, &[]);
    assert_eq!(publication.outcome().coverage(), ScopeOutcome::Failed);
    assert!(matches!(
        publication.outcome(),
        PulumiImportOutcome::Failed(PulumiIngestError::ReadFailed)
    ));
    Ok(())
}

#[test]
fn mismatched_artifact_path_or_provenance_is_rejected() -> Result<(), Box<dyn Error>> {
    let pulumi = provenance()?;
    let graph = complete_graph()?;
    let other_path = SourceKey {
        repository: REPOSITORY,
        revision: REVISION,
        path: "stacks/other.export.json",
    };
    let path_mismatch = super::ingest_pulumi_export(
        PulumiExportEvidence::Supplied(PulumiArtifactEvidence {
            file: ArtifactFile {
                path: PATH,
                bytes: EXPORT,
            },
            source: other_path,
            provenance: Some(&pulumi),
        }),
        &graph,
        &[],
    );
    assert!(matches!(
        path_mismatch,
        PulumiImportOutcome::Failed(PulumiIngestError::ArtifactIdentityMismatch)
    ));

    let terraform = parse_source_provenance(REPOSITORY, REVISION, PATH, SourceKind::Terraform)?;
    let provenance_mismatch = super::ingest_pulumi_export(
        PulumiExportEvidence::Supplied(PulumiArtifactEvidence {
            file: ArtifactFile {
                path: PATH,
                bytes: EXPORT,
            },
            source: pulumi.key(),
            provenance: Some(&terraform),
        }),
        &graph,
        &[],
    );
    assert!(matches!(
        provenance_mismatch,
        PulumiImportOutcome::Failed(PulumiIngestError::ArtifactIdentityMismatch)
    ));
    Ok(())
}

#[test]
fn existing_source_association_caller_rejects_malformed_input_after_valid_delivery()
-> Result<(), Box<dyn Error>> {
    let provenance = provenance()?;
    let mut associated = 0;
    let mut all_linked = true;
    visit_pulumi_associations(
        ArtifactFile {
            path: PATH,
            bytes: EXPORT,
        },
        REPOSITORY,
        REVISION,
        Some(&provenance),
        |association| {
            associated += 1;
            all_linked &= matches!(
                association,
                DeclarationAssociation::SourceLinked(linked)
                    if linked.source() == provenance.key() && linked.kind() == SourceKind::Pulumi
            );
        },
    )?;
    assert_eq!(associated, 2);
    assert!(all_linked);

    let mut stale_rows = 0;
    assert!(
        visit_pulumi_associations(
            ArtifactFile {
                path: PATH,
                bytes: MALFORMED
            },
            REPOSITORY,
            REVISION,
            Some(&provenance),
            |_| stale_rows += 1,
        )
        .is_err()
    );
    assert_eq!(stale_rows, 0);
    Ok(())
}
