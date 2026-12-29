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

use inventory_assessment::iac::adoption::{
    Adoption, SourceCoverage, classify_cloudformation_resource,
    classify_resource_from_declarations, match_and_classify_cloudformation,
};
use inventory_assessment::iac::cloudformation_coverage::{
    PaginationOutcome, StackCoverage, StackListEvidence, classify_stack_coverage,
};
use inventory_assessment::iac::cloudformation_matching::{
    CfnInventoryIndex, CfnKindMapping, Decision, DeclarationIdentity, MatchedCfnDeclaration,
    RelationshipEvidence, UnresolvedReason,
};
use inventory_assessment::iac::cloudformation_resources::parse_template;
use inventory_assessment::iac::cloudformation_stack::{StackRecord, parse_stack};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use serde_json::json;
use std::error::Error;

const ACCOUNT: &str = "111122223333";
const REGION: &str = "us-east-1";
const KIND: &str = "aws::ec2::instance";
const PHYSICAL_ID: &str = "i-cfn-match";
const EXACT_TEMPLATE: &[u8] =
    br#"{"Resources":{"App":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-cfn-match"}}}"#;
const MIXED_TEMPLATE: &[u8] = br#"{"Resources":{"App":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-cfn-match"},"Missing":{"Type":"AWS::EC2::Instance"}}}"#;
const REVERSED_MIXED_TEMPLATE: &[u8] = br#"{"Resources":{"Missing":{"Type":"AWS::EC2::Instance"},"App":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-cfn-match"}}}"#;
const EXACT_AND_ABSENT_TEMPLATE: &[u8] = br#"{"Resources":{"App":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-cfn-match"},"Absent":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-absent"}}}"#;
const REVERSED_EXACT_AND_ABSENT_TEMPLATE: &[u8] = br#"{"Resources":{"Absent":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-absent"},"App":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-cfn-match"}}}"#;
const EXACT_AND_AMBIGUOUS_TEMPLATE: &[u8] = br#"{"Resources":{"App":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-cfn-match"},"Ambiguous":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-ambiguous"}}}"#;
const REVERSED_EXACT_AND_AMBIGUOUS_TEMPLATE: &[u8] = br#"{"Resources":{"Ambiguous":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-ambiguous"},"App":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-cfn-match"}}}"#;

fn resource_key(account: &str, region: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(KIND)?,
        id: ResourceId::parse(id)?,
    })
}

fn mapping() -> Result<CfnKindMapping, Box<dyn Error>> {
    Ok(CfnKindMapping::new(
        "AWS::EC2::Instance",
        Kind::parse(KIND)?,
    )?)
}

fn stack() -> Result<StackRecord, Box<dyn Error>> {
    let record = json!({
        "StackId": "arn:aws:cloudformation:us-east-1:111122223333:stack/app/id",
        "StackStatus": "CREATE_COMPLETE"
    });
    Ok(parse_stack(&record, Region::parse(REGION)?)?)
}

fn complete_coverage(region: &Region) -> StackCoverage<'_> {
    let no_stacks: [StackRecord; 0] = [];
    classify_stack_coverage(
        region,
        StackListEvidence::Succeeded {
            pagination: PaginationOutcome::Exhausted,
            pages: 1,
            stacks: &no_stacks,
        },
    )
}

fn matched_declarations(
    template: &[u8],
    node: &ResourceKey,
) -> Result<Vec<MatchedCfnDeclaration>, Box<dyn Error>> {
    parse_template(template)?
        .into_iter()
        .map(|declaration| {
            let identity = match declaration.physical_id.as_ref() {
                Some(id) if id.as_str() == PHYSICAL_ID => DeclarationIdentity::Linked(node.clone()),
                Some(id) if id.as_str() == "i-ambiguous" => {
                    DeclarationIdentity::Unresolved(UnresolvedReason::Ambiguous { count: 2 })
                }
                Some(_) => DeclarationIdentity::Unresolved(UnresolvedReason::NoExactIdentity),
                None => DeclarationIdentity::Unresolved(UnresolvedReason::MissingPhysicalId),
            };
            let relationship = if matches!(&identity, DeclarationIdentity::Linked(_)) {
                RelationshipEvidence::Verified
            } else {
                RelationshipEvidence::NotVerified
            };
            Ok(MatchedCfnDeclaration {
                declaration,
                identity,
                relationship,
                source_artifact: None,
                template_path: None,
            })
        })
        .collect()
}

#[test]
fn reducer_preserves_exact_and_blocks_adverse_matches_in_either_order() -> Result<(), Box<dyn Error>>
{
    let region = Region::parse(REGION)?;
    let coverage = complete_coverage(&region);
    let node = resource_key(ACCOUNT, REGION, PHYSICAL_ID)?;
    for template in [MIXED_TEMPLATE, REVERSED_MIXED_TEMPLATE] {
        let declarations = matched_declarations(template, &node)?;
        if classify_cloudformation_resource(&coverage, &declarations) != Adoption::Unknown {
            return Err("mixed exact and unverified declarations were adopted".into());
        }
    }
    for template in [
        EXACT_AND_AMBIGUOUS_TEMPLATE,
        REVERSED_EXACT_AND_AMBIGUOUS_TEMPLATE,
    ] {
        let declarations = matched_declarations(template, &node)?;
        if classify_cloudformation_resource(&coverage, &declarations) != Adoption::Unknown {
            return Err("mixed exact and ambiguous declarations were adopted".into());
        }
    }
    for decisions in [
        [Decision::Linked, Decision::Ambiguous],
        [Decision::Ambiguous, Decision::Linked],
    ] {
        if classify_resource_from_declarations(SourceCoverage::Complete, &decisions)
            != Adoption::Unknown
        {
            return Err("adverse declaration priority depended on order".into());
        }
    }
    let exact = matched_declarations(EXACT_TEMPLATE, &node)?;
    if classify_cloudformation_resource(&coverage, &exact) != Adoption::Adopted {
        return Err("exact declaration was not adopted".into());
    }
    for template in [
        EXACT_AND_ABSENT_TEMPLATE,
        REVERSED_EXACT_AND_ABSENT_TEMPLATE,
    ] {
        let declarations = matched_declarations(template, &node)?;
        if classify_cloudformation_resource(&coverage, &declarations) != Adoption::Adopted {
            return Err("absent declaration blocked an exact match".into());
        }
    }
    Ok(())
}

#[test]
fn combined_scope_mismatch_is_unverified_and_absence_is_unmanaged() -> Result<(), Box<dyn Error>> {
    let account_only = resource_key("999988887777", REGION, PHYSICAL_ID)?;
    let region_only = resource_key(ACCOUNT, "us-west-2", PHYSICAL_ID)?;
    let absent = resource_key(ACCOUNT, REGION, "i-different")?;
    let cases = [
        (
            vec![account_only.clone(), region_only.clone()],
            UnresolvedReason::AccountAndRegionMismatch,
            Adoption::Unknown,
        ),
        (
            vec![region_only, account_only],
            UnresolvedReason::AccountAndRegionMismatch,
            Adoption::Unknown,
        ),
        (
            vec![absent],
            UnresolvedReason::NoExactIdentity,
            Adoption::Unmanaged,
        ),
    ];
    let declarations = parse_template(EXACT_TEMPLATE)?;
    let region = Region::parse(REGION)?;
    let coverage = complete_coverage(&region);
    for (nodes, reason, expected) in cases {
        let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &[],
            evidence: &[],
        })?;
        let index = CfnInventoryIndex::build(&graph, &[])?;
        let (matched, adoption) = match_and_classify_cloudformation(
            &index,
            &stack()?,
            &declarations,
            &[mapping()?],
            &coverage,
        )?;
        let declaration = matched
            .declarations
            .first()
            .ok_or("matched declaration is absent")?;
        if declaration.identity != DeclarationIdentity::Unresolved(reason) {
            return Err("unexpected declaration identity".into());
        }
        if adoption != expected {
            return Err("unexpected adoption decision".into());
        }
    }
    Ok(())
}
