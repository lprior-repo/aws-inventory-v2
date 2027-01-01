use inventory_assessment::iac::cdk_assembly::ArtifactFile;
use inventory_assessment::iac::git_source::{
    SourceKey, SourceKind, SourceProvenance, parse_source_provenance,
};
use inventory_assessment::iac::pulumi_export::parse_pulumi_export;
use inventory_assessment::iac::pulumi_ingest::{
    PulumiArtifactEvidence, PulumiExportEvidence, PulumiImport, PulumiImportMatch,
    PulumiImportOutcome, PulumiImportPublication, ingest_pulumi_export,
};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_core::inventory::ScopeOutcome;

use super::declarations::assert_pulumi_export;

const MAX_FUZZ_BYTES: usize = 16_384;
const REPOSITORY: &str = "https://example.com/pulumi";
const REVISION: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const PATH: &str = "fuzz/export.json";
const MALFORMED: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"broken"}]}}"#;

fn provenance() -> Option<SourceProvenance<'static>> {
    parse_source_provenance(REPOSITORY, REVISION, PATH, SourceKind::Pulumi).ok()
}

fn graph() -> Option<CanonicalGraph<'static>> {
    CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &[],
        evidence: &[],
    })
    .ok()
}

fn evidence<'artifact, 'source>(
    bytes: &'artifact [u8],
    provenance: &'source SourceProvenance<'static>,
) -> PulumiExportEvidence<'artifact, 'source> {
    PulumiExportEvidence::Supplied(PulumiArtifactEvidence {
        file: ArtifactFile { path: PATH, bytes },
        source: SourceKey {
            repository: REPOSITORY,
            revision: REVISION,
            path: PATH,
        },
        provenance: Some(provenance),
    })
}

fn assert_projection<'artifact, 'source, 'inventory>(
    import: &PulumiImport<'artifact, 'source, 'inventory>,
    bytes: &'artifact [u8],
    source: SourceKey<'artifact>,
) {
    assert_eq!(import.source(), source);
    assert_eq!(import.artifact_file().bytes, bytes);
    assert_pulumi_export(bytes, None, import.export());
    assert_eq!(import.matches().len(), import.export().resources().len());
    for (index, actual) in import.matches().iter().enumerate() {
        assert_eq!(
            import.declaration(index),
            import.export().resources().get(index)
        );
        let declaration_index = match actual {
            PulumiImportMatch::Linked {
                declaration_index, ..
            }
            | PulumiImportMatch::Unresolved {
                declaration_index, ..
            }
            | PulumiImportMatch::NonCloud { declaration_index } => *declaration_index,
        };
        assert_eq!(declaration_index, index);
    }
}

fn assert_complete_projection<'artifact, 'source, 'inventory>(
    outcome: &PulumiImportOutcome<'artifact, 'source, 'inventory>,
    bytes: &'artifact [u8],
    source: SourceKey<'artifact>,
) {
    assert!(matches!(outcome, PulumiImportOutcome::Complete(_)));
    if let PulumiImportOutcome::Complete(import) = outcome {
        assert_eq!(import.coverage(), ScopeOutcome::Complete);
        assert_projection(import, bytes, source);
    }
}

fn assert_partial_projection<'artifact, 'source, 'inventory>(
    outcome: &PulumiImportOutcome<'artifact, 'source, 'inventory>,
    bytes: &'artifact [u8],
    source: SourceKey<'artifact>,
) {
    assert!(matches!(outcome, PulumiImportOutcome::Partial(_)));
    if let PulumiImportOutcome::Partial(import) = outcome {
        assert_eq!(import.coverage(), ScopeOutcome::Partial);
        assert_projection(import, bytes, source);
    }
}

const VALID_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","custom":true,"id":"bucket-1"}]}}"#;

pub(super) fn seed() {
    let (Some(provenance), Some(graph)) = (provenance(), graph()) else {
        return;
    };
    let source = provenance.key();
    let expected = parse_pulumi_export(VALID_EXPORT).expect("fixed Pulumi fuzz seed is valid");
    let complete = ingest_pulumi_export(evidence(VALID_EXPORT, &provenance), &graph, &[]);
    assert_complete_projection(&complete, VALID_EXPORT, source);

    let partial_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &[],
        edges: &[],
        evidence: &[],
    })
    .expect("empty partial graph is valid");
    let partial = ingest_pulumi_export(evidence(VALID_EXPORT, &provenance), &partial_graph, &[]);
    assert_partial_projection(&partial, VALID_EXPORT, source);
    if let PulumiImportOutcome::Partial(import) = partial {
        assert_eq!(import.export().resources(), expected.resources());
        assert_eq!(import.declaration(0), expected.resources().first());
        assert_eq!(import.matches().len(), expected.resources().len());
    }
}

pub(super) fn check(bytes: &[u8]) {
    if bytes.len() > MAX_FUZZ_BYTES {
        return;
    }
    let (Some(provenance), Some(graph)) = (provenance(), graph()) else {
        return;
    };
    let source = provenance.key();
    let parsed = parse_pulumi_export(bytes);
    let mut publication = PulumiImportPublication::default();
    publication.replace(evidence(bytes, &provenance), &graph, &[]);
    assert_eq!(
        matches!(parsed, Ok(_)),
        matches!(publication.outcome(), PulumiImportOutcome::Complete(_))
    );
    match parsed {
        Ok(_) => {
            match publication.outcome() {
                PulumiImportOutcome::Complete(import) => {
                    assert_projection(import, bytes, source);
                }
                _ => panic!("unexpected Pulumi ingestion outcome"),
            }
            publication.replace(evidence(MALFORMED, &provenance), &graph, &[]);
            assert!(matches!(
                publication.outcome(),
                PulumiImportOutcome::Failed(_)
            ));
            assert_eq!(publication.outcome().coverage(), ScopeOutcome::Failed);
            publication.replace(evidence(bytes, &provenance), &graph, &[]);
            match publication.outcome() {
                PulumiImportOutcome::Complete(import) => {
                    assert_projection(import, bytes, source);
                }
                _ => panic!("unexpected Pulumi ingestion outcome"),
            }
        }
        Err(_) => {
            assert!(matches!(
                publication.outcome(),
                PulumiImportOutcome::Failed(_)
            ));
            assert_eq!(publication.outcome().coverage(), ScopeOutcome::Failed);
        }
    }
    let failed = ingest_pulumi_export(PulumiExportEvidence::ReadFailed, &graph, &[]);
    assert!(matches!(failed, PulumiImportOutcome::Failed(_)));
    assert_eq!(failed.coverage(), ScopeOutcome::Failed);
}
