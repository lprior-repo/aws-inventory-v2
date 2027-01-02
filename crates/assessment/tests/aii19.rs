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

use inventory_assessment::evidence::edge::{NativeAuthorityEvidence, ScopeEvidence};
use inventory_assessment::iac::cdk_assembly::ArtifactFile;
use inventory_assessment::iac::cloudformation_coverage::{
    PaginationOutcome, StackListEvidence, classify_stack_coverage,
};
use inventory_assessment::iac::cloudformation_matching::CfnKindMapping;
use inventory_assessment::iac::cloudformation_stack::{StackRecord, parse_stack};
use inventory_assessment::iac::declared_config::DeclaredConfigSource;
use inventory_assessment::iac::git_source::{
    SourceKind, SourceProvenance, parse_source_provenance,
};
use inventory_assessment::iac::import_suggestions::{
    ImportCommand, ImportPreview, ImportRejection, ImportSuggestion, ImportSuggestionError,
    NativeImportEvidence, preview_import_suggestions,
};
use inventory_assessment::iac::pulumi_export::PulumiProviderReference;
use inventory_assessment::iac::pulumi_ingest::{PulumiArtifactEvidence, PulumiExportEvidence};
use inventory_assessment::iac::pulumi_matching::PulumiProviderScope;
use inventory_assessment::iac::terraform_coverage::StateFileEvidence;
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::snapshot::s05::{Endpoint, EndpointEvidence, Reference, ReferenceScope};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{AccountId, EdgeSource, Kind, Observation, Region, ScopeOutcome};
use inventory_core::record::{Exclusions, ValueRef};
use std::error::Error;

#[path = "aii10/support.rs"]
mod support;

type TestResult = Result<(), Box<dyn Error>>;
macro_rules! check {
    ($condition:expr) => {
        if !$condition {
            return Err(
                std::io::Error::other(format!("check failed: {}", stringify!($condition))).into(),
            );
        }
    };
}

macro_rules! check_eq {
    ($left:expr, $right:expr $(,)?) => {
        match (&($left), &($right)) {
            (left, right) => {
                if left != right {
                    return Err(std::io::Error::other(format!(
                        "check failed: {left:?} != {right:?}"
                    ))
                    .into());
                }
            }
        }
    };
}

const REPOSITORY: &str = "https://example.com/inventory";
const REVISION: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const PROVIDER: &str = "urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id";
const EMPTY_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[]}}"#;
const EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","id":"bucket-1","inputs":{"bucket":"bucket-1"}}]}}"#;
const COMPONENT_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","custom":false,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","id":"bucket-1","inputs":{}}]}}"#;
const ESCAPING_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket's","type":"aws:s3/bucket:Bucket","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","id":"bucket's","inputs":{}}]}}"#;
const AMBIGUOUS_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::first","type":"aws:s3/bucket:Bucket","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","id":"bucket-1","inputs":{}},{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::second","type":"aws:s3/bucket:Bucket","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","id":"bucket-1","inputs":{}}]}}"#;

fn evidence<'a>(
    bytes: &'a [u8],
    path: &'a str,
    provenance: &'a SourceProvenance<'a>,
) -> PulumiExportEvidence<'a, 'a> {
    PulumiExportEvidence::Supplied(PulumiArtifactEvidence {
        file: ArtifactFile { path, bytes },
        source: provenance.key(),
        provenance: Some(provenance),
    })
}

fn provenance(path: &str) -> Result<SourceProvenance<'_>, Box<dyn Error>> {
    Ok(parse_source_provenance(
        REPOSITORY,
        REVISION,
        path,
        SourceKind::Pulumi,
    )?)
}

fn suggested(preview: &ImportPreview) -> Result<&ImportSuggestion, Box<dyn Error>> {
    match preview {
        ImportPreview::Suggested(suggestion) => Ok(suggestion),
        ImportPreview::Rejected(reason) => {
            Err(format!("expected suggestion, got {reason:?}").into())
        }
    }
}

fn rejected(preview: &ImportPreview) -> Result<ImportRejection, Box<dyn Error>> {
    match preview {
        ImportPreview::Rejected(reason) => Ok(*reason),
        ImportPreview::Suggested(suggestion) => {
            Err(format!("expected rejection, got {:?}", suggestion.native_id()).into())
        }
    }
}

fn words(command: &ImportCommand) -> Vec<&str> {
    core::iter::once(command.program())
        .chain(command.arguments().iter().map(String::as_str))
        .collect()
}

fn target_index(graph: &CanonicalGraph<'_>, id: &str) -> Result<usize, Box<dyn Error>> {
    graph
        .nodes()
        .iter()
        .position(|node| node.id.as_str() == id)
        .ok_or_else(|| format!("fixture target {id} is absent").into())
}

fn with_scoped_graph<R>(
    action: impl FnOnce(&CanonicalGraph<'_>, ScopeEvidence<'_, '_>) -> Result<R, Box<dyn Error>>,
) -> Result<R, Box<dyn Error>> {
    let source = Endpoint::new("123456789012", "us-east-1", "aws::ec2::instance", "owner")?;
    let target = Endpoint::new("123456789012", "us-east-1", "aws::s3::Bucket", "bucket-1")?;
    let reference = Reference::new(
        &ReferenceScope::new(target.account(), target.region(), target.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        target.id(),
        &[target.kind()],
    )?;
    let edge = support::edge_support::resolved_outcome_for(
        source,
        "owns",
        EdgeSource::ReviewedRule,
        reference,
        target,
        &["captured-edge", "physical-id"],
    )?;
    let nodes = [source.resource_key()?, target.resource_key()?];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: std::slice::from_ref(&edge),
        evidence: &[],
    })?;
    let record = inventory_core::record::scalar_record(ValueRef::Text("source"))?;
    let observation = Observation::new(source.resource_key()?, record, &Exclusions::none(), None)?;
    let entries = [EndpointEvidence::new(&observation, &[])];
    let records = support::edge_support::committed(&entries, &[])?;
    let evidence = records.evidence(&entries)?;
    let native = NativeAuthorityEvidence::new(&evidence)?;
    let scope = ScopeEvidence::new(source, 1, &[ScopeOutcome::Complete], &edge)?
        .with_native_authority(&native, 0)?;
    action(&graph, scope)
}

fn stack() -> Result<StackRecord, Box<dyn Error>> {
    Ok(parse_stack(
        &serde_json::json!({
            "StackId": "arn:aws:cloudformation:us-east-1:123456789012:stack/app/id",
            "StackStatus": "CREATE_COMPLETE"
        }),
        Region::parse("us-east-1")?,
    )?)
}

fn cloudformation_mapping() -> Result<CfnKindMapping, Box<dyn Error>> {
    Ok(CfnKindMapping::new(
        "AWS::S3::Bucket",
        Kind::parse("aws::s3::Bucket")?,
    )?)
}

fn terraform_mapping()
-> Result<inventory_assessment::iac::import_suggestions::NativeKindMapping, Box<dyn Error>> {
    Ok(
        inventory_assessment::iac::import_suggestions::NativeKindMapping::new(
            "aws_s3_bucket",
            Kind::parse("aws::s3::Bucket")?,
        )?,
    )
}

#[test]
fn unadopted_inventory_and_separate_verified_custom_target_are_suggested_then_adopted_is_rejected()
-> TestResult {
    let provider = PulumiProviderReference::parse(PROVIDER)?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = [PulumiProviderScope {
        provider: &provider,
        account: &account,
        region: &region,
    }];
    support::with_verified_graph("bucket-1", SnapshotCoverage::Complete, |graph| {
        let current_provenance = provenance("captures/current.json")?;
        let target_provenance = provenance("captures/target.json")?;
        let current = NativeImportEvidence::Pulumi {
            evidence: evidence(EMPTY_EXPORT, "captures/current.json", &current_provenance),
            provider_scopes: &scopes,
        };
        let target_evidence = evidence(EXPORT, "captures/target.json", &target_provenance);
        let target = NativeImportEvidence::Pulumi {
            evidence: target_evidence,
            provider_scopes: &scopes,
        };
        let accepted = preview_import_suggestions(graph, current, target)?;
        let index = target_index(graph, "bucket-1")?;
        let suggestion = suggested(accepted.get(index).ok_or("missing preview")?)?;
        check_eq!(suggestion.format(), DeclaredConfigSource::PulumiCustom);
        check_eq!(suggestion.target(), "bucket");
        check_eq!(suggestion.native_id(), "bucket-1");
        let command = suggestion.command().ok_or("missing Pulumi command")?;
        check_eq!(
            words(command),
            [
                "pulumi",
                "import",
                "aws:s3/bucket:Bucket",
                "bucket",
                "bucket-1",
            ]
        );

        let adopted = NativeImportEvidence::Pulumi {
            evidence: target_evidence,
            provider_scopes: &scopes,
        };
        let previews = preview_import_suggestions(graph, adopted, target)?;
        check_eq!(
            rejected(previews.get(index).ok_or("missing preview")?)?,
            ImportRejection::AlreadyAdopted
        );
        Ok(())
    })
}

#[test]
fn ambiguous_component_stale_and_unverified_targets_never_reuse_success() -> TestResult {
    let provider = PulumiProviderReference::parse(PROVIDER)?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = [PulumiProviderScope {
        provider: &provider,
        account: &account,
        region: &region,
    }];
    support::with_verified_graph("bucket-1", SnapshotCoverage::Complete, |graph| {
        let current_provenance = provenance("captures/current.json")?;
        let current = NativeImportEvidence::Pulumi {
            evidence: evidence(EMPTY_EXPORT, "captures/current.json", &current_provenance),
            provider_scopes: &scopes,
        };
        let index = target_index(graph, "bucket-1")?;
        for (path, bytes, expected) in [
            (
                "captures/ambiguous.json",
                AMBIGUOUS_EXPORT,
                ImportRejection::AmbiguousIdentity,
            ),
            (
                "captures/component.json",
                COMPONENT_EXPORT,
                ImportRejection::UnsupportedFormat,
            ),
        ] {
            let target_provenance = provenance(path)?;
            let target = NativeImportEvidence::Pulumi {
                evidence: evidence(bytes, path, &target_provenance),
                provider_scopes: &scopes,
            };
            let previews = preview_import_suggestions(graph, current, target)?;
            check_eq!(
                rejected(previews.get(index).ok_or("missing preview")?)?,
                expected
            );
        }
        let target_provenance = provenance("captures/target.json")?;
        let target = NativeImportEvidence::Pulumi {
            evidence: evidence(EXPORT, "captures/target.json", &target_provenance),
            provider_scopes: &scopes,
        };
        let stale = NativeImportEvidence::Pulumi {
            evidence: PulumiExportEvidence::NotSupplied,
            provider_scopes: &scopes,
        };
        let previews = preview_import_suggestions(graph, stale, target)?;
        check_eq!(
            rejected(previews.get(index).ok_or("missing preview")?)?,
            ImportRejection::StaleEvidence
        );
        Ok(())
    })?;

    support::with_unverified_graph("bucket-1", |graph| {
        let current_provenance = provenance("captures/current.json")?;
        let target_provenance = provenance("captures/target.json")?;
        let current = NativeImportEvidence::Pulumi {
            evidence: evidence(EMPTY_EXPORT, "captures/current.json", &current_provenance),
            provider_scopes: &scopes,
        };
        let target = NativeImportEvidence::Pulumi {
            evidence: evidence(EXPORT, "captures/target.json", &target_provenance),
            provider_scopes: &scopes,
        };
        let previews = preview_import_suggestions(graph, current, target)?;
        let index = target_index(graph, "bucket-1")?;
        check_eq!(
            rejected(previews.get(index).ok_or("missing preview")?)?,
            ImportRejection::UnverifiedEvidence
        );
        Ok(())
    })
}

#[test]
fn native_identity_and_name_keep_exact_shell_escaping() -> TestResult {
    let id = "bucket's";
    let provider = PulumiProviderReference::parse(PROVIDER)?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = [PulumiProviderScope {
        provider: &provider,
        account: &account,
        region: &region,
    }];
    support::with_verified_graph(id, SnapshotCoverage::Complete, |graph| {
        let current_provenance = provenance("captures/current.json")?;
        let target_provenance = provenance("captures/target.json")?;
        let current = NativeImportEvidence::Pulumi {
            evidence: evidence(EMPTY_EXPORT, "captures/current.json", &current_provenance),
            provider_scopes: &scopes,
        };
        let target = NativeImportEvidence::Pulumi {
            evidence: evidence(ESCAPING_EXPORT, "captures/target.json", &target_provenance),
            provider_scopes: &scopes,
        };
        let previews = preview_import_suggestions(graph, current, target)?;
        let suggestion = suggested(
            previews
                .get(target_index(graph, id)?)
                .ok_or("missing preview")?,
        )?;
        check_eq!(suggestion.native_id(), id);
        let command = suggestion.command().ok_or("missing Pulumi command")?;
        check_eq!(
            command.preview()?,
            "'pulumi' 'import' 'aws:s3/bucket:Bucket' 'bucket'\\''s' 'bucket'\\''s'"
        );
        Ok(())
    })
}

#[test]
fn cloudformation_current_and_target_artifacts_are_assessed_independently() -> TestResult {
    const EMPTY: &[u8] = br#"{"Resources":{}}"#;
    const TARGET: &[u8] =
        br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket","PhysicalResourceId":"bucket-1"}}}"#;
    with_scoped_graph(|graph, scope| {
        let scopes = [scope];
        let stack = stack()?;
        let stacks = [stack.clone()];
        let region = Region::parse("us-east-1")?;
        let coverage = classify_stack_coverage(
            &region,
            StackListEvidence::Succeeded {
                pagination: PaginationOutcome::Exhausted,
                pages: 1,
                stacks: &stacks,
            },
        );
        let mappings = [cloudformation_mapping()?];
        let current = NativeImportEvidence::CloudFormation {
            stack: &stack,
            template: EMPTY,
            mappings: &mappings,
            coverage: &coverage,
            scopes: &scopes,
        };
        let target = NativeImportEvidence::CloudFormation {
            stack: &stack,
            template: TARGET,
            mappings: &mappings,
            coverage: &coverage,
            scopes: &scopes,
        };
        let previews = preview_import_suggestions(graph, current, target)?;
        let index = target_index(graph, "bucket-1")?;
        let suggestion = suggested(previews.get(index).ok_or("missing preview")?)?;
        check_eq!(suggestion.format(), DeclaredConfigSource::CloudFormation);
        check_eq!(suggestion.target(), "Bucket");
        check_eq!(suggestion.native_id(), "bucket-1");
        check!(suggestion.command().is_none());
        let adopted = preview_import_suggestions(graph, target, target)?;
        check_eq!(
            rejected(adopted.get(index).ok_or("missing preview")?)?,
            ImportRejection::AlreadyAdopted
        );
        Ok(())
    })
}

#[test]
fn terraform_and_opentofu_use_their_own_state_identity_and_commands() -> TestResult {
    const EMPTY: &[u8] = br#"{"version":4,"serial":1,"lineage":"L","resources":[]}"#;
    const TERRAFORM_TARGET: &[u8] = br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"provider[\"registry.terraform.io/hashicorp/aws\"]","instances":[{"id":"bucket-1","attributes":{"id":"bucket-1"}}]}]}"#;
    const OPENTOFU_TARGET: &[u8] = br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"]","instances":[{"id":"bucket-1","attributes":{"id":"bucket-1"}}]}]}"#;
    with_scoped_graph(|graph, scope| {
        let scopes = [scope];
        let mappings = [terraform_mapping()?];
        for (format, program, target_bytes) in [
            (
                DeclaredConfigSource::Terraform,
                "terraform",
                TERRAFORM_TARGET,
            ),
            (DeclaredConfigSource::OpenTofu, "tofu", OPENTOFU_TARGET),
        ] {
            let make = |bytes| match format {
                DeclaredConfigSource::Terraform => NativeImportEvidence::Terraform {
                    state: StateFileEvidence::Readable(bytes),
                    mappings: &mappings,
                    scopes: &scopes,
                },
                DeclaredConfigSource::OpenTofu => NativeImportEvidence::OpenTofu {
                    state: StateFileEvidence::Readable(bytes),
                    mappings: &mappings,
                    scopes: &scopes,
                },
                _ => unreachable!(),
            };
            let previews = preview_import_suggestions(graph, make(EMPTY), make(target_bytes))?;
            let index = target_index(graph, "bucket-1")?;
            let suggestion = suggested(previews.get(index).ok_or("missing preview")?)?;
            check_eq!(suggestion.format(), format);
            check_eq!(suggestion.target(), "aws_s3_bucket.bucket");
            check_eq!(suggestion.native_id(), "bucket-1");
            let command = suggestion.command().ok_or("missing Terraform command")?;
            check_eq!(
                words(command),
                [program, "import", "aws_s3_bucket.bucket", "bucket-1",]
            );
            let adopted =
                preview_import_suggestions(graph, make(target_bytes), make(target_bytes))?;
            check_eq!(
                rejected(adopted.get(index).ok_or("missing preview")?)?,
                ImportRejection::AlreadyAdopted
            );
        }
        Ok(())
    })
}

#[test]
fn mismatched_native_formats_are_not_published() -> TestResult {
    let provider = PulumiProviderReference::parse(PROVIDER)?;
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scopes = [PulumiProviderScope {
        provider: &provider,
        account: &account,
        region: &region,
    }];
    support::with_verified_graph("bucket-1", SnapshotCoverage::Complete, |graph| {
        let provenance = provenance("captures/target.json")?;
        let pulumi = NativeImportEvidence::Pulumi {
            evidence: evidence(EXPORT, "captures/target.json", &provenance),
            provider_scopes: &scopes,
        };
        let terraform = NativeImportEvidence::Terraform {
            state: StateFileEvidence::NotSupplied,
            mappings: &[],
            scopes: &[],
        };
        check_eq!(
            preview_import_suggestions(graph, pulumi, terraform),
            Err(ImportSuggestionError::MismatchedNativeFormats)
        );
        Ok(())
    })
}
