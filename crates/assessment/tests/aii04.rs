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
use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::iac::adoption::{Adoption, match_and_classify_cloudformation};
use inventory_assessment::iac::cloudformation_coverage::{
    PaginationOutcome, StackListEvidence, classify_stack_coverage,
};
use inventory_assessment::iac::cloudformation_matching::{
    CfnInventoryIndex, CfnKindMapping, DeclarationIdentity, MAX_KIND_MAPPINGS,
    MAX_MATCH_DECLARATIONS, MatchError, MatchTemplateError, MatchedCfnDeclaration, MatchedCfnStack,
    RelationshipEvidence, UnresolvedReason, match_parsed_template,
};
use inventory_assessment::iac::cloudformation_stack::parse_stack;
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope, ResolutionStatus,
};
use inventory_assessment::snapshot::s06::{AuthoritySnapshot, RecordOutcome};

#[path = "../test_support/census.rs"]
mod census;
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{
    AccountId, EdgeSource, Kind, Observation, Region, ResourceId, ResourceKey, ScopeOutcome,
};
use inventory_core::record::{Exclusions, FieldId, KeyRef, RecordBuilder, ValueRef};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::error::Error;

const ACCOUNT: &str = "111122223333";
const REGION: &str = "us-east-1";
const KIND: &str = "aws::ec2::instance";
const PHYSICAL_ID: &str = "i-cfn-match";
const TEMPLATE: &[u8] = br#"{"Resources":{"App":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-cfn-match"},"Missing":{"Type":"AWS::EC2::Instance"}}}"#;

fn resource_key(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn graph_with_coverage<'a>(
    nodes: &'a [ResourceKey],
    coverage: SnapshotCoverage,
) -> Result<CanonicalGraph<'a>, Box<dyn Error>> {
    Ok(CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage,
        nodes,
        edges: &[],
        evidence: &[],
    })?)
}

fn unrelated_partial_finding() -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/111122223333")?;
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Partial,
        reason_code: ReasonCode::PartialCoverage,
        observed_at_ms: 2,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Incremental { usd_micros: 1_000 },
    })?;
    let source = b"unrelated-partial-observation";
    let reference = EvidenceReference::from_bytes(sha2::Sha256::digest(source).into());
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"aii04.unrelated",
            rule_version: b"v1",
            subject_key: b"other-resource",
            evidence_source: source,
            evidence_reference: reference,
            period: 1,
            envelope,
        },
    )?)
}

fn stack() -> Result<inventory_assessment::iac::cloudformation_stack::StackRecord, Box<dyn Error>> {
    let record = json!({
        "StackId": "arn:aws:cloudformation:us-east-1:111122223333:stack/app/id",
        "StackStatus": "CREATE_COMPLETE"
    });
    Ok(parse_stack(&record, Region::parse(REGION)?)?)
}

fn mapping() -> Result<CfnKindMapping, Box<dyn Error>> {
    Ok(CfnKindMapping::new(
        "AWS::EC2::Instance",
        Kind::parse(KIND)?,
    )?)
}

fn index_for<'graph, 'data>(
    graph: &'graph CanonicalGraph<'data>,
) -> Result<CfnInventoryIndex<'graph, 'data, 'graph>, Box<dyn Error>> {
    Ok(CfnInventoryIndex::build(graph, &[])?)
}

fn declaration_at(
    stack: &MatchedCfnStack,
    position: usize,
) -> Result<&MatchedCfnDeclaration, Box<dyn Error>> {
    stack
        .declarations
        .get(position)
        .ok_or_else(|| "matched declaration position is absent".into())
}

fn assert_primary_rejection_recovery(
    index: &CfnInventoryIndex<'_, '_, '_>,
    stack: &inventory_assessment::iac::cloudformation_stack::StackRecord,
    mappings: &[CfnKindMapping],
    node: &ResourceKey,
) -> Result<(), Box<dyn Error>> {
    let accepted = index.match_template(stack, TEMPLATE, mappings)?;
    assert_eq!(
        declaration_at(&accepted, 0)?.identity,
        DeclarationIdentity::Linked(node.clone())
    );
    assert_eq!(
        declaration_at(&accepted, 1)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::MissingPhysicalId),
    );
    let rejected_template = br#"{"Resources":{"Unknown":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-unknown"}}}"#;
    let rejected = index.match_template(stack, rejected_template, mappings)?;
    assert_eq!(
        declaration_at(&rejected, 0)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::NoExactIdentity),
    );
    let recovered = index.match_template(stack, TEMPLATE, mappings)?;
    assert_eq!(
        declaration_at(&recovered, 0)?.identity,
        DeclarationIdentity::Linked(node.clone())
    );
    let parsed_consumer = match_parsed_template(index, stack, TEMPLATE, mappings)?;
    assert_eq!(parsed_consumer.stack_id, recovered.stack_id);
    assert_eq!(
        declaration_at(&parsed_consumer, 0)?.identity,
        DeclarationIdentity::Linked(node.clone())
    );
    assert_eq!(
        declaration_at(&parsed_consumer, 1)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::MissingPhysicalId),
    );
    let declarations =
        inventory_assessment::iac::cloudformation_resources::parse_template(TEMPLATE)?;
    let direct = index.match_stack(stack, &declarations, mappings)?;
    assert_eq!(
        declaration_at(&direct, 0)?.identity,
        DeclarationIdentity::Linked(node.clone())
    );
    assert_eq!(
        declaration_at(&direct, 1)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::MissingPhysicalId),
    );
    Ok(())
}

fn assert_mapping_ambiguity(
    stack: &inventory_assessment::iac::cloudformation_stack::StackRecord,
    node: &ResourceKey,
) -> Result<(), Box<dyn Error>> {
    let duplicate_nodes = [node.clone(), node.clone()];
    assert!(graph_with_coverage(&duplicate_nodes, SnapshotCoverage::Complete).is_err());
    let colliding_ids = [
        node.clone(),
        resource_key(ACCOUNT, "us-west-2", KIND, PHYSICAL_ID)?,
    ];
    let collision_graph = graph_with_coverage(&colliding_ids, SnapshotCoverage::Complete)?;
    let collision_index = index_for(&collision_graph)?;
    let collision = collision_index.match_template(stack, TEMPLATE, &[mapping()?])?;
    assert_eq!(
        declaration_at(&collision, 0)?.identity,
        DeclarationIdentity::Linked(node.clone()),
    );
    let unique = [node.clone()];
    let unique_graph = graph_with_coverage(&unique, SnapshotCoverage::Complete)?;
    let unique_index = index_for(&unique_graph)?;
    let duplicate_mapping = [mapping()?, mapping()?];
    let duplicate_result = unique_index.match_template(stack, TEMPLATE, &duplicate_mapping)?;
    assert_eq!(
        declaration_at(&duplicate_result, 0)?.identity,
        DeclarationIdentity::Linked(node.clone()),
    );

    let ambiguous_nodes = [
        node.clone(),
        resource_key(ACCOUNT, REGION, "aws::ec2::volume", PHYSICAL_ID)?,
    ];
    let ambiguous_graph = graph_with_coverage(&ambiguous_nodes, SnapshotCoverage::Complete)?;
    let ambiguous_index = index_for(&ambiguous_graph)?;
    let mappings = [
        mapping()?,
        CfnKindMapping::new("AWS::EC2::Instance", Kind::parse("aws::ec2::volume")?)?,
    ];
    let ambiguous = ambiguous_index.match_template(stack, TEMPLATE, &mappings)?;
    assert_eq!(
        declaration_at(&ambiguous, 0)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::Ambiguous { count: 2 }),
    );
    let single_mapping = [mapping()?];
    let exact_among_unrelated = ambiguous_index.match_template(stack, TEMPLATE, &single_mapping)?;
    assert_eq!(
        declaration_at(&exact_among_unrelated, 0)?.identity,
        DeclarationIdentity::Linked(node.clone()),
    );
    let unsupported = [
        mapping()?,
        CfnKindMapping::new("AWS::EC2::Instance", Kind::parse("aws::ec2::volume")?)?,
        CfnKindMapping::new(
            "AWS::EC2::Instance",
            Kind::parse("aws::ec2::networkinterface")?,
        )?,
    ];
    let resolved_unsupported = unique_index.match_template(stack, TEMPLATE, &unsupported)?;
    assert_eq!(
        declaration_at(&resolved_unsupported, 0)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::AmbiguousTypeMapping),
    );
    let no_id = unique_index.match_stack(
        stack,
        &[
            inventory_assessment::iac::cloudformation_resources::CfnDeclaration {
                logical_id: inventory_assessment::iac::cloudformation_resources::LogicalId::parse(
                    "NoId",
                )?,
                resource_type:
                    inventory_assessment::iac::cloudformation_resources::ResourceType::parse(
                        "AWS::EC2::Instance",
                    )?,
                physical_id: None,
            },
        ],
        &[mapping()?],
    )?;
    assert_eq!(
        declaration_at(&no_id, 0)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::MissingPhysicalId),
    );
    assert_duplicate_declarations_preserve_output_order(&unique_index, stack, node)?;
    Ok(())
}

fn assert_duplicate_declarations_preserve_output_order(
    index: &CfnInventoryIndex<'_, '_, '_>,
    stack: &inventory_assessment::iac::cloudformation_stack::StackRecord,
    node: &ResourceKey,
) -> Result<(), Box<dyn Error>> {
    let template = br#"{"Resources":{"Missing":{"Type":"AWS::EC2::Instance"},"Repeat":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-cfn-match"},"RepeatAgain":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-cfn-match"}}}"#;
    let result = index.match_template(stack, template, &[mapping()?])?;
    let [missing, first, repeated] = result.declarations.as_ref() else {
        return Err("duplicate declaration output cardinality changed".into());
    };
    assert_eq!(missing.declaration.logical_id.as_str(), "Missing");
    assert_eq!(
        missing.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::MissingPhysicalId),
    );
    assert_eq!(first.declaration.logical_id.as_str(), "Repeat");
    assert_eq!(first.identity, DeclarationIdentity::Linked(node.clone()));
    assert_eq!(repeated.declaration.logical_id.as_str(), "RepeatAgain");
    assert_eq!(repeated.identity, DeclarationIdentity::Linked(node.clone()));
    Ok(())
}

fn assert_partial_candidates(
    stack: &inventory_assessment::iac::cloudformation_stack::StackRecord,
    node: &ResourceKey,
) -> Result<(), Box<dyn Error>> {
    let empty: [ResourceKey; 0] = [];
    let partial_empty = graph_with_coverage(&empty, SnapshotCoverage::Partial)?;
    let empty_index = index_for(&partial_empty)?;
    let no_candidate = empty_index.match_template(stack, TEMPLATE, &[mapping()?])?;
    assert_eq!(
        declaration_at(&no_candidate, 0)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::IncompleteInventory),
    );

    let nodes = [node.clone()];
    let partial = graph_with_coverage(&nodes, SnapshotCoverage::Partial)?;
    let index = index_for(&partial)?;
    let template = br#"{"Resources":{"Known":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-cfn-match"},"Unknown":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-unobserved"},"Missing":{"Type":"AWS::EC2::Instance"}}}"#;
    let result = index.match_template(stack, template, &[mapping()?])?;
    assert_eq!(
        declaration_at(&result, 0)?.identity,
        DeclarationIdentity::Linked(node.clone())
    );
    assert_eq!(
        declaration_at(&result, 1)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::IncompleteInventory),
    );
    assert_eq!(
        declaration_at(&result, 2)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::MissingPhysicalId),
    );

    let multiple_mappings = [
        mapping()?,
        CfnKindMapping::new("AWS::EC2::Instance", Kind::parse("aws::ec2::volume")?)?,
    ];
    let multiple = index.match_template(stack, TEMPLATE, &multiple_mappings)?;
    assert_eq!(
        declaration_at(&multiple, 0)?.identity,
        DeclarationIdentity::Linked(node.clone()),
    );
    Ok(())
}

fn assert_scope_mismatches(
    stack: &inventory_assessment::iac::cloudformation_stack::StackRecord,
) -> Result<(), Box<dyn Error>> {
    let mappings = [mapping()?];
    let foreign_account = [resource_key("999988887777", REGION, KIND, PHYSICAL_ID)?];
    let account_graph = graph_with_coverage(&foreign_account, SnapshotCoverage::Complete)?;
    let account_index = index_for(&account_graph)?;
    let account = account_index.match_template(stack, TEMPLATE, &mappings)?;
    assert_eq!(
        declaration_at(&account, 0)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::AccountMismatch),
    );

    let foreign_region = [resource_key(ACCOUNT, "us-west-2", KIND, PHYSICAL_ID)?];
    let region_graph = graph_with_coverage(&foreign_region, SnapshotCoverage::Complete)?;
    let region_index = index_for(&region_graph)?;
    let region = region_index.match_template(stack, TEMPLATE, &mappings)?;
    assert_eq!(
        declaration_at(&region, 0)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::RegionMismatch),
    );

    let foreign_both = [resource_key(
        "999988887777",
        "us-west-2",
        KIND,
        PHYSICAL_ID,
    )?];
    let both_graph = graph_with_coverage(&foreign_both, SnapshotCoverage::Complete)?;
    let both_index = index_for(&both_graph)?;
    let both = both_index.match_template(stack, TEMPLATE, &mappings)?;
    assert_eq!(
        declaration_at(&both, 0)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::AccountAndRegionMismatch),
    );

    let mixed_scopes = [
        resource_key("999988887777", REGION, KIND, PHYSICAL_ID)?,
        resource_key(ACCOUNT, "us-west-2", KIND, PHYSICAL_ID)?,
    ];
    let mixed_graph = graph_with_coverage(&mixed_scopes, SnapshotCoverage::Complete)?;
    let mixed_index = index_for(&mixed_graph)?;
    let mixed = mixed_index.match_template(stack, TEMPLATE, &mappings)?;
    assert_eq!(
        declaration_at(&mixed, 0)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::AccountAndRegionMismatch),
    );

    let wrong_kind = [resource_key(
        ACCOUNT,
        REGION,
        "aws::ec2::volume",
        PHYSICAL_ID,
    )?];
    let wrong_kind_graph = graph_with_coverage(&wrong_kind, SnapshotCoverage::Complete)?;
    let wrong_kind_index = index_for(&wrong_kind_graph)?;
    let wrong_kind_result = wrong_kind_index.match_template(stack, TEMPLATE, &mappings)?;
    assert_eq!(
        declaration_at(&wrong_kind_result, 0)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::NoExactIdentity),
    );
    Ok(())
}

fn assert_match_limits(
    index: &CfnInventoryIndex<'_, '_, '_>,
    stack: &inventory_assessment::iac::cloudformation_stack::StackRecord,
    node: &ResourceKey,
) -> Result<(), Box<dyn Error>> {
    let parsed = inventory_assessment::iac::cloudformation_resources::parse_template(TEMPLATE)?;
    let declaration = parsed
        .first()
        .cloned()
        .ok_or("parsed template has no declaration")?;
    let boundary = vec![declaration.clone(); MAX_MATCH_DECLARATIONS];
    let accepted = index.match_stack(stack, &boundary, &[mapping()?])?;
    assert_eq!(accepted.declarations.len(), MAX_MATCH_DECLARATIONS);
    let excessive_count = MAX_MATCH_DECLARATIONS
        .checked_add(1)
        .ok_or("declaration limit overflow")?;
    let excessive = vec![declaration; excessive_count];
    assert!(matches!(
        index.match_stack(stack, &excessive, &[mapping()?]),
        Err(MatchError::MatchInputLimitExceeded)
    ));
    let too_many_mapping_count = MAX_KIND_MAPPINGS
        .checked_add(1)
        .ok_or("mapping limit overflow")?;
    let too_many_mappings = vec![mapping()?; too_many_mapping_count];
    assert!(matches!(
        index.match_stack(stack, &parsed, &too_many_mappings),
        Err(MatchError::MatchInputLimitExceeded)
    ));
    let mappings = vec![mapping()?; MAX_KIND_MAPPINGS];
    let accepted_mappings = index.match_stack(stack, &parsed, &mappings)?;
    assert_eq!(
        declaration_at(&accepted_mappings, 0)?.identity,
        DeclarationIdentity::Linked(node.clone()),
    );
    Ok(())
}

fn evidence_frame(
    kind: SectionKind,
    count: u32,
    offset: usize,
    bytes: &[u8],
) -> Result<SectionFrame, Box<dyn Error>> {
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

fn verified_self_reference(source: Endpoint<'_>) -> Result<ReferenceOutcome<'_>, Box<dyn Error>> {
    verified_reference(source, source)
}

fn complete_live_authority(
    resource_count: u32,
) -> Result<AuthoritySnapshot<'static>, Box<dyn Error>> {
    let mut authority = census::complete(resource_count, 1);
    authority
        .scopes
        .first_mut()
        .ok_or("complete census has no scope")?
        .key =
        b"\0\0\0\x0c111122223333\0\0\0\x09us-east-1\0\0\0\x03ec2\0\0\0\x11DescribeInstances\0";
    authority.validate()?;
    Ok(authority)
}

fn verified_reference<'a>(
    source: Endpoint<'a>,
    target: Endpoint<'a>,
) -> Result<ReferenceOutcome<'a>, Box<dyn Error>> {
    let mut observations = Vec::new();
    if source == target {
        observations.push(target_observation(target, target.id())?);
    } else {
        let source_row = source_observation(source, "unrelated")?;
        let target_row = target_observation(target, target.id())?;
        if source < target {
            observations.push(source_row);
            observations.push(target_row);
        } else {
            observations.push(target_row);
            observations.push(source_row);
        }
    }
    let entries: Vec<_> = observations
        .iter()
        .map(|observation| EndpointEvidence::new(observation, &[]))
        .collect();
    let (directory, file) = verified_snapshot(&entries)?;
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let reference = Reference::new(
        &ReferenceScope::new(target.account(), target.region(), target.kind()),
        RelationTargetMode::SelectedFields,
        &[101],
        target.id(),
        &[target.kind()],
    )?;
    Ok(ReferenceOutcome::resolved_with_evidence(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference,
        target,
        &(&evidence, &["identity-match", "relationship-verified"]),
    )?)
}

fn verified_snapshot(
    entries: &[EndpointEvidence<'_>],
) -> Result<(SectionDirectory, Vec<u8>), Box<dyn Error>> {
    let count = u32::try_from(entries.len())?;
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        entries,
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut records),
    )?;
    let authority = complete_live_authority(count)?;
    let authority_bytes = authority.encode()?;
    let mut file = vec![0; 256];
    let records_offset = file.len();
    file.extend_from_slice(&records);
    let records_frame = evidence_frame(SectionKind::Records, count, records_offset, &records)?;
    let authority_offset = file.len();
    file.extend_from_slice(&authority_bytes);
    let scope_count = u32::try_from(authority.scopes.len())?;
    let authority_frame = evidence_frame(
        SectionKind::Authority,
        scope_count,
        authority_offset,
        &authority_bytes,
    )?;
    let directory = SectionDirectory::build(
        (1_u8 << SectionKind::Records as u8) | (1_u8 << SectionKind::Authority as u8),
        vec![records_frame, authority_frame],
        u64::try_from(file.len())?,
    )?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or("snapshot header exceeds its reserved prefix")?
        .copy_from_slice(&header);
    Ok((directory, file))
}

fn target_observation(target: Endpoint<'_>, value: &str) -> Result<Observation, Box<dyn Error>> {
    let mut record = RecordBuilder::new(4096, 32, 10)?;
    record.begin_map(None)?;
    record.scalar(
        Some(KeyRef::Field(FieldId::new(101)?)),
        ValueRef::Text(value),
    )?;
    record.end()?;
    Ok(Observation::new(
        target.resource_key()?,
        record.finish()?,
        &Exclusions::none(),
        None,
    )?)
}

fn source_observation(
    source: Endpoint<'_>,
    target_id: &str,
) -> Result<Observation, Box<dyn Error>> {
    let mut builder = RecordBuilder::new(4096, 32, 10)?;
    builder.begin_map(None)?;
    builder.scalar(
        Some(KeyRef::Field(FieldId::new(101)?)),
        ValueRef::Text(target_id),
    )?;
    builder.end()?;
    let record = builder.finish()?;
    Ok(Observation::new(
        source.resource_key()?,
        record,
        &Exclusions::none(),
        None,
    )?)
}

fn assert_relationship_outcome(
    node: &ResourceKey,
    observed: &[ReferenceOutcome<'_>],
    outcomes: &[ScopeOutcome],
    expected_count: usize,
    expected: RelationshipEvidence,
    bind_native_authority: bool,
) -> Result<(), Box<dyn Error>> {
    let nodes = [node.clone()];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: observed,
        evidence: &[],
    })?;
    let source = observed.first().ok_or("verified reference is absent")?;
    with_scope(
        source,
        expected_count,
        outcomes,
        bind_native_authority,
        |scope| {
            let scopes = [scope];
            let index = CfnInventoryIndex::build(&graph, &scopes)?;
            let matched = index.match_template(&stack()?, TEMPLATE, &[mapping()?])?;
            assert_eq!(
                declaration_at(&matched, 0)?.identity,
                DeclarationIdentity::Linked(node.clone()),
            );
            assert_eq!(declaration_at(&matched, 0)?.relationship, expected);
            Ok(())
        },
    )
}

fn with_scope<R>(
    reference: &ReferenceOutcome<'_>,
    expected_count: usize,
    outcomes: &[ScopeOutcome],
    bind_native_authority: bool,
    action: impl FnOnce(ScopeEvidence<'_, '_>) -> Result<R, Box<dyn Error>>,
) -> Result<R, Box<dyn Error>> {
    let source = reference.from();
    let observation = target_observation(source, source.id())?;
    let entries = [EndpointEvidence::new(&observation, &[])];
    let (directory, file) = verified_snapshot(&entries)?;
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&evidence)?;
    let scope = ScopeEvidence::new(source, expected_count, outcomes, reference)?;
    let inner_scope = if bind_native_authority {
        scope.with_native_authority(&native, 0)?
    } else {
        scope
    };
    action(inner_scope)
}

fn assert_partial_verified_relationships() -> Result<(), Box<dyn Error>> {
    let target = Endpoint::new(ACCOUNT, REGION, KIND, PHYSICAL_ID)?;
    let node = target.resource_key()?;
    let nodes = [node.clone()];
    let observed = [verified_self_reference(target)?];
    let complete = [ScopeOutcome::Complete];
    assert_relationship_outcome(
        &node,
        &observed,
        &complete,
        1,
        RelationshipEvidence::NotVerified,
        false,
    )?;
    assert_relationship_outcome(
        &node,
        &observed,
        &complete,
        1,
        RelationshipEvidence::Verified,
        true,
    )?;
    let missing_graph = graph_with_coverage(&nodes, SnapshotCoverage::Partial)?;
    let missing_index = CfnInventoryIndex::build(&missing_graph, &[])?;
    let missing = missing_index.match_template(&stack()?, TEMPLATE, &[mapping()?])?;
    assert_eq!(
        declaration_at(&missing, 0)?.identity,
        DeclarationIdentity::Linked(node.clone()),
    );
    assert_eq!(
        declaration_at(&missing, 0)?.relationship,
        RelationshipEvidence::NotVerified,
    );
    let observed_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &observed,
        evidence: &[],
    })?;
    let no_scope_index = CfnInventoryIndex::build(&observed_graph, &[])?;
    let no_scope = no_scope_index.match_template(&stack()?, TEMPLATE, &[mapping()?])?;
    assert_eq!(
        declaration_at(&no_scope, 0)?.identity,
        DeclarationIdentity::Linked(node.clone()),
    );
    assert_eq!(
        declaration_at(&no_scope, 0)?.relationship,
        RelationshipEvidence::NotVerified,
    );

    let complete_and_partial = [ScopeOutcome::Complete, ScopeOutcome::Partial];
    assert_relationship_outcome(
        &node,
        &observed,
        &complete_and_partial,
        2,
        RelationshipEvidence::NotVerified,
        true,
    )?;
    let failed = [ScopeOutcome::Complete, ScopeOutcome::Failed];
    assert_relationship_outcome(
        &node,
        &observed,
        &failed,
        2,
        RelationshipEvidence::NotVerified,
        true,
    )?;
    let inaccessible = [ScopeOutcome::Inaccessible];
    assert_relationship_outcome(
        &node,
        &observed,
        &inaccessible,
        1,
        RelationshipEvidence::NotVerified,
        true,
    )?;
    Ok(())
}

fn assert_verified_mismatched_target_does_not_link_relationship() -> Result<(), Box<dyn Error>> {
    let candidate = Endpoint::new(ACCOUNT, REGION, KIND, PHYSICAL_ID)?;
    let other_target = Endpoint::new(ACCOUNT, REGION, KIND, "i-different-target")?;
    let candidate_node = candidate.resource_key()?;
    let target_node = other_target.resource_key()?;
    let nodes = [candidate_node.clone(), target_node];
    let edge = verified_reference(candidate, other_target)?;
    assert_eq!(edge.resolution(), ResolutionStatus::VerifiedResolved);
    let edges = [edge];
    let outcomes = [ScopeOutcome::Complete];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    })?;
    with_scope(&edges[0], 1, &outcomes, true, |scope| {
        let scopes = [scope];
        let index = CfnInventoryIndex::build(&graph, &scopes)?;
        let matched = index.match_template(&stack()?, TEMPLATE, &[mapping()?])?;
        assert_eq!(
            declaration_at(&matched, 0)?.identity,
            DeclarationIdentity::Linked(candidate_node),
        );
        assert_eq!(
            declaration_at(&matched, 0)?.relationship,
            RelationshipEvidence::NotVerified,
        );
        Ok(())
    })
}

fn assert_unverified_claim_does_not_link_relationship() -> Result<(), Box<dyn Error>> {
    let candidate = Endpoint::new(ACCOUNT, REGION, KIND, PHYSICAL_ID)?;
    let source = Endpoint::new(ACCOUNT, REGION, KIND, "i-unverified-source")?;
    let reference = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedFields,
        &[101],
        "not-observed",
        &[KIND],
    )?;
    let claim = ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference,
        candidate,
        &["unverified-cfn-target"],
    )?;
    assert_eq!(claim.resolution(), ResolutionStatus::UnverifiedClaim);
    let nodes = [candidate.resource_key()?, source.resource_key()?];
    let edges = [claim];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    })?;
    let outcomes = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::for_target(candidate, 1, &outcomes)?;
    let scopes = [scope];
    let index = CfnInventoryIndex::build(&graph, &scopes)?;
    let template = br#"{"Resources":{"Known":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-cfn-match"},"Unknown":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-unknown"}}}"#;
    let result = index.match_template(&stack()?, template, &[mapping()?])?;
    assert_eq!(
        declaration_at(&result, 0)?.identity,
        DeclarationIdentity::Linked(nodes[0].clone()),
    );
    assert_eq!(
        declaration_at(&result, 0)?.relationship,
        RelationshipEvidence::NotVerified,
    );
    assert_eq!(
        declaration_at(&result, 1)?.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::IncompleteInventory),
    );
    Ok(())
}

fn assert_unrelated_partial_coverage_preserves_relationship(
    target: Endpoint<'_>,
    node: &ResourceKey,
) -> Result<(), Box<dyn Error>> {
    let unrelated_source = Endpoint::new(ACCOUNT, REGION, KIND, "i-unrelated-source")?;
    let source_node = unrelated_source.resource_key()?;
    let nodes = [node.clone(), source_node];
    let verified = verified_self_reference(target)?;
    let unrelated_claim = ReferenceOutcome::resolved(
        unrelated_source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        Reference::new(
            &ReferenceScope::new(ACCOUNT, REGION, KIND),
            RelationTargetMode::SelectedFields,
            &[101],
            PHYSICAL_ID,
            &[KIND],
        )?,
        target,
        &["unrelated-cfn-claim"],
    )?;
    let edges = [unrelated_claim, verified];
    let unrelated_evidence = [unrelated_partial_finding()?];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &unrelated_evidence,
    })?;
    let complete = [ScopeOutcome::Complete];
    with_scope(&edges[1], 1, &complete, true, |scope| {
        let scopes = [scope];
        let index = CfnInventoryIndex::build(&graph, &scopes)?;
        let matched = index.match_template(&stack()?, TEMPLATE, &[mapping()?])?;
        assert_eq!(
            declaration_at(&matched, 0)?.identity,
            DeclarationIdentity::Linked(node.clone())
        );
        assert_eq!(
            declaration_at(&matched, 0)?.relationship,
            RelationshipEvidence::Verified
        );
        Ok(())
    })
}

fn assert_failed_scope_does_not_verify_relationship() -> Result<(), Box<dyn Error>> {
    let target = Endpoint::new(ACCOUNT, REGION, KIND, PHYSICAL_ID)?;
    let node = target.resource_key()?;
    let observed = [verified_self_reference(target)?];
    let failed = [ScopeOutcome::Complete, ScopeOutcome::Failed];
    assert_relationship_outcome(
        &node,
        &observed,
        &failed,
        2,
        RelationshipEvidence::NotVerified,
        true,
    )
}

fn assert_adoption_boundary_uses_verified_matcher() -> Result<(), Box<dyn Error>> {
    let node = resource_key(ACCOUNT, REGION, KIND, PHYSICAL_ID)?;
    let nodes = [node.clone()];
    let edge = verified_self_reference(Endpoint::new(ACCOUNT, REGION, KIND, PHYSICAL_ID)?)?;
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: std::slice::from_ref(&edge),
        evidence: &[],
    })?;
    let region = Region::parse(REGION)?;
    let no_stacks: [inventory_assessment::iac::cloudformation_stack::StackRecord; 0] = [];
    let coverage = classify_stack_coverage(
        &region,
        StackListEvidence::Succeeded {
            pagination: PaginationOutcome::Exhausted,
            pages: 1,
            stacks: &no_stacks,
        },
    );
    let declarations =
        inventory_assessment::iac::cloudformation_resources::parse_template(TEMPLATE)?;
    let stack = stack()?;
    with_scope(&edge, 1, &[ScopeOutcome::Complete], true, |scope| {
        let unscoped = CfnInventoryIndex::build(&graph, &[])?;
        let (_, unverified) = match_and_classify_cloudformation(
            &unscoped,
            &stack,
            &declarations,
            &[mapping()?],
            &coverage,
        )?;
        if unverified != Adoption::Unknown {
            return Err("unscoped match did not preserve unknown adoption".into());
        }
        let scopes = [scope];
        let index = CfnInventoryIndex::build(&graph, &scopes)?;
        let (matched, adopted) = match_and_classify_cloudformation(
            &index,
            &stack,
            &declarations,
            &[mapping()?],
            &coverage,
        )?;
        if declaration_at(&matched, 0)?.relationship != RelationshipEvidence::Verified {
            return Err("scoped match did not preserve verified relationship".into());
        }
        if adopted != Adoption::Unknown {
            return Err("scoped match did not preserve unknown adoption".into());
        }
        let (_, unmanaged) =
            match_and_classify_cloudformation(&index, &stack, &[], &[mapping()?], &coverage)?;
        if unmanaged != Adoption::Unmanaged {
            return Err("empty template did not preserve unmanaged adoption".into());
        }
        Ok(())
    })
}

fn assert_cdk_consumer_matches_parsed_artifact() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::iac::cdk_assembly::ArtifactFile;
    use inventory_assessment::iac::cdk_declarations::extract_declarations;

    let node = resource_key(ACCOUNT, REGION, KIND, PHYSICAL_ID)?;
    let nodes = [node.clone()];
    let graph = graph_with_coverage(&nodes, SnapshotCoverage::Complete)?;
    let index = index_for(&graph)?;
    let stack = stack()?;
    let manifest = br#"{"artifacts":{"app":{"type":"aws:cloudformation:stack","properties":{"templateFile":"app.template.json"}}}}"#;
    let files = [ArtifactFile {
        path: "app.template.json",
        bytes: TEMPLATE,
    }];
    let assembly = extract_declarations(manifest, &files)?;
    let matched = inventory_assessment::iac::cloudformation_matching::match_cdk_assembly(
        &index,
        &stack,
        &assembly,
        "app",
        &[mapping()?],
    )?;
    let [linked, missing] = matched.as_ref() else {
        return Err("matched CDK artifact cardinality changed".into());
    };
    assert_eq!(linked.identity, DeclarationIdentity::Linked(node));
    assert_eq!(linked.source_artifact.as_deref(), Some("app"));
    assert_eq!(linked.template_path.as_deref(), Some("app.template.json"));
    assert_eq!(
        missing.identity,
        DeclarationIdentity::Unresolved(UnresolvedReason::MissingPhysicalId),
    );
    Ok(())
}
#[test]
fn parsed_template_matches_identity_and_recovers_after_rejection() -> Result<(), Box<dyn Error>> {
    let node = resource_key(ACCOUNT, REGION, KIND, PHYSICAL_ID)?;
    let nodes = [node.clone()];
    let graph = graph_with_coverage(&nodes, SnapshotCoverage::Complete)?;
    let longest_id = "p".repeat(1024);
    let parsed_boundary = inventory_assessment::iac::cloudformation_resources::parse_template(
        format!(r#"{{"Resources":{{"Boundary":{{"Type":"AWS::EC2::Instance","PhysicalResourceId":"{longest_id}"}}}}}}"#).as_bytes(),
    )?;
    assert_eq!(
        parsed_boundary
            .first()
            .and_then(|declaration| declaration.physical_id.as_ref())
            .map(|id| id.as_str()),
        Some(longest_id.as_str()),
    );
    let overlong_id = "p".repeat(1025);
    assert!(matches!(
        inventory_assessment::iac::cloudformation_resources::parse_template(
            format!(r#"{{"Resources":{{"Boundary":{{"Type":"AWS::EC2::Instance","PhysicalResourceId":"{overlong_id}"}}}}}}"#).as_bytes(),
        ),
        Err(inventory_assessment::iac::cloudformation_resources::TemplateError::InvalidPhysicalId),
    ));
    let index = index_for(&graph)?;
    let stack = stack()?;
    let mappings = [mapping()?];
    assert!(matches!(
        index.match_template(
            &stack,
            br#"{"Resources":{"Invalid":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"bad\nid"}}}"#,
            &mappings,
        ),
        Err(MatchTemplateError::Template(
            inventory_assessment::iac::cloudformation_resources::TemplateError::InvalidPhysicalId
        )),
    ));
    assert_primary_rejection_recovery(&index, &stack, &mappings, &node)?;
    assert_mapping_ambiguity(&stack, &node)?;
    assert_partial_candidates(&stack, &node)?;
    assert_scope_mismatches(&stack)?;
    assert_match_limits(&index, &stack, &node)?;
    assert_unverified_claim_does_not_link_relationship()?;
    assert_verified_mismatched_target_does_not_link_relationship()?;
    assert_failed_scope_does_not_verify_relationship()?;
    assert_partial_verified_relationships()?;
    let target = Endpoint::new(ACCOUNT, REGION, KIND, PHYSICAL_ID)?;
    assert_unrelated_partial_coverage_preserves_relationship(target, &node)?;
    assert_adoption_boundary_uses_verified_matcher()?;
    assert_cdk_consumer_matches_parsed_artifact()?;
    Ok(())
}
