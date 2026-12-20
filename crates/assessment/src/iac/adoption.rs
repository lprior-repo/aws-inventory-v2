mod decision;

use decision::reduce_declaration_flags;
pub use decision::{Adoption, DeclarationMatch, SourceCoverage, classify_source};

use super::cloudformation_coverage::{CoverageState, StackCoverage};
use super::cloudformation_matching::{
    CfnInventoryIndex, CfnKindMapping, Decision, DeclarationIdentity, MatchedCfnDeclaration,
    MatchedCfnStack, RelationshipEvidence, UnresolvedReason,
};
use super::cloudformation_resources::CfnDeclaration;
use super::cloudformation_stack::StackRecord;
use super::terraform_coverage::TerraformCoverage;
use crate::evidence::fact::CoverageClass;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceEvidence {
    pub coverage: SourceCoverage,
    pub declaration_match: DeclarationMatch,
}

pub fn classify_resource(evidence: &[SourceEvidence]) -> Adoption {
    if evidence.iter().any(|source| {
        classify_source(source.coverage, source.declaration_match) == Adoption::Adopted
    }) {
        return Adoption::Adopted;
    }
    if evidence.is_empty()
        || evidence
            .iter()
            .any(|source| source.coverage != SourceCoverage::Complete)
    {
        return Adoption::Unknown;
    }
    if evidence.iter().any(|source| {
        matches!(
            source.declaration_match,
            DeclarationMatch::Ambiguous | DeclarationMatch::Unverified
        )
    }) {
        return Adoption::Unknown;
    }
    Adoption::Unmanaged
}

impl SourceCoverage {
    pub fn from_cloudformation(coverage: &StackCoverage<'_>) -> SourceCoverage {
        Self::from_cloudformation_with_class(coverage.state(), coverage.coverage_class())
    }

    pub fn from_cloudformation_with_class(
        state: CoverageState,
        coverage_class: CoverageClass,
    ) -> SourceCoverage {
        match (state, coverage_class) {
            (CoverageState::Complete, CoverageClass::Fresh) => SourceCoverage::Complete,
            (CoverageState::Complete, _) => SourceCoverage::Partial,
            (CoverageState::Unobserved, _) => SourceCoverage::Unobserved,
            (CoverageState::Failed, CoverageClass::Partial) => SourceCoverage::Partial,
            (CoverageState::Failed, _) => SourceCoverage::Failed,
        }
    }

    pub fn from_terraform(coverage: &TerraformCoverage) -> SourceCoverage {
        match coverage {
            TerraformCoverage::Complete(_) => SourceCoverage::Complete,
            TerraformCoverage::Failed(_) => SourceCoverage::Failed,
            TerraformCoverage::Unobserved(_) => SourceCoverage::Unobserved,
        }
    }
}

impl DeclarationMatch {
    pub fn from_declaration_identity(identity: &DeclarationIdentity) -> DeclarationMatch {
        match identity {
            DeclarationIdentity::Linked(_) => DeclarationMatch::Exact,
            DeclarationIdentity::Unresolved(UnresolvedReason::Ambiguous { .. })
            | DeclarationIdentity::Unresolved(UnresolvedReason::AmbiguousTypeMapping) => {
                DeclarationMatch::Ambiguous
            }
            DeclarationIdentity::Unresolved(
                UnresolvedReason::MissingPhysicalId
                | UnresolvedReason::UnsupportedResourceType
                | UnresolvedReason::AccountMismatch
                | UnresolvedReason::RegionMismatch
                | UnresolvedReason::AccountAndRegionMismatch
                | UnresolvedReason::IncompleteInventory,
            ) => DeclarationMatch::Unverified,
            DeclarationIdentity::Unresolved(UnresolvedReason::NoExactIdentity) => {
                DeclarationMatch::None
            }
        }
    }
}

impl DeclarationMatch {
    pub fn from_cloudformation_decision(decision: Decision) -> DeclarationMatch {
        match decision {
            Decision::Linked => DeclarationMatch::Exact,
            Decision::Ambiguous | Decision::AmbiguousMapping => DeclarationMatch::Ambiguous,
            Decision::NoMatch => DeclarationMatch::None,
            Decision::Incomplete | Decision::Missing | Decision::Unsupported => {
                DeclarationMatch::Unverified
            }
        }
    }
}

pub fn classify_resource_from_declarations(
    coverage: SourceCoverage,
    decisions: &[Decision],
) -> Adoption {
    classify_source(coverage, reduce_declarations(decisions))
}

/// Consumer entry for real CloudFormation match results. Unverified relationship
/// evidence remains unverified even when the matcher found an identity.
/// Run the matcher and classify its real output; callers cannot accidentally
/// classify bare identities while skipping relationship verification.
pub fn match_and_classify_cloudformation(
    index: &CfnInventoryIndex<'_, '_, '_>,
    stack: &StackRecord,
    declarations: &[CfnDeclaration],
    mappings: &[CfnKindMapping],
    coverage: &StackCoverage<'_>,
) -> Result<(MatchedCfnStack, Adoption), super::cloudformation_matching::MatchError> {
    let matched = index.match_stack(stack, declarations, mappings)?;
    let adoption = matched.adoption(coverage);
    Ok((matched, adoption))
}

impl MatchedCfnStack {
    /// Classify the stack's matcher output against the source coverage boundary.
    pub fn adoption(&self, coverage: &StackCoverage<'_>) -> Adoption {
        classify_cloudformation_resource(coverage, &self.declarations)
    }
}

pub fn classify_cloudformation_resource(
    coverage: &StackCoverage<'_>,
    declarations: &[MatchedCfnDeclaration],
) -> Adoption {
    let declaration_match = reduce_matched_declarations(declarations);
    classify_source(
        SourceCoverage::from_cloudformation(coverage),
        declaration_match,
    )
}

fn reduce_matched_declarations(declarations: &[MatchedCfnDeclaration]) -> DeclarationMatch {
    let (mut exact, mut ambiguous, mut unverified) = (false, false, false);
    for declaration in declarations {
        if matches!(declaration.identity, DeclarationIdentity::Linked(_))
            && declaration.relationship != RelationshipEvidence::Verified
        {
            unverified = true;
            continue;
        }
        match DeclarationMatch::from_declaration_identity(&declaration.identity) {
            DeclarationMatch::Exact => exact = true,
            DeclarationMatch::Ambiguous => ambiguous = true,
            DeclarationMatch::Unverified => unverified = true,
            DeclarationMatch::None => {}
        }
    }
    reduce_declaration_flags(exact, ambiguous, unverified)
}

fn reduce_declarations(decisions: &[Decision]) -> DeclarationMatch {
    let (mut exact, mut ambiguous, mut unverified) = (false, false, false);
    for decision in decisions {
        match DeclarationMatch::from_cloudformation_decision(*decision) {
            DeclarationMatch::Exact => exact = true,
            DeclarationMatch::Ambiguous => ambiguous = true,
            DeclarationMatch::Unverified => unverified = true,
            DeclarationMatch::None => {}
        }
    }
    reduce_declaration_flags(exact, ambiguous, unverified)
}

#[cfg(test)]
mod tests {
    use super::{
        Adoption, CfnInventoryIndex, CfnKindMapping, DeclarationIdentity, DeclarationMatch,
        SourceCoverage, SourceEvidence, UnresolvedReason, classify_cloudformation_resource,
        classify_resource, classify_resource_from_declarations, classify_source,
        match_and_classify_cloudformation,
    };
    use crate::iac::cloudformation_coverage::{
        CoverageState, PaginationOutcome, StackListEvidence, classify_stack_coverage,
    };
    use crate::iac::cloudformation_matching::Decision;
    use crate::iac::terraform_coverage::{StateFileEvidence, classify_state_source};
    use inventory_core::inventory::Region;

    fn region() -> Region {
        Region::parse("us-east-1").unwrap()
    }

    #[test]
    fn exhaustive_source_truth_table() {
        let table = [
            (
                SourceCoverage::Complete,
                DeclarationMatch::Exact,
                Adoption::Adopted,
            ),
            (
                SourceCoverage::Complete,
                DeclarationMatch::Ambiguous,
                Adoption::Unknown,
            ),
            (
                SourceCoverage::Complete,
                DeclarationMatch::None,
                Adoption::Unmanaged,
            ),
            (
                SourceCoverage::Complete,
                DeclarationMatch::Unverified,
                Adoption::Unknown,
            ),
            (
                SourceCoverage::Partial,
                DeclarationMatch::Exact,
                Adoption::Unknown,
            ),
            (
                SourceCoverage::Partial,
                DeclarationMatch::Ambiguous,
                Adoption::Unknown,
            ),
            (
                SourceCoverage::Partial,
                DeclarationMatch::None,
                Adoption::Unknown,
            ),
            (
                SourceCoverage::Partial,
                DeclarationMatch::Unverified,
                Adoption::Unknown,
            ),
            (
                SourceCoverage::Failed,
                DeclarationMatch::Exact,
                Adoption::Unknown,
            ),
            (
                SourceCoverage::Failed,
                DeclarationMatch::Ambiguous,
                Adoption::Unknown,
            ),
            (
                SourceCoverage::Failed,
                DeclarationMatch::None,
                Adoption::Unknown,
            ),
            (
                SourceCoverage::Failed,
                DeclarationMatch::Unverified,
                Adoption::Unknown,
            ),
            (
                SourceCoverage::Unobserved,
                DeclarationMatch::Exact,
                Adoption::Unknown,
            ),
            (
                SourceCoverage::Unobserved,
                DeclarationMatch::Ambiguous,
                Adoption::Unknown,
            ),
            (
                SourceCoverage::Unobserved,
                DeclarationMatch::None,
                Adoption::Unknown,
            ),
            (
                SourceCoverage::Unobserved,
                DeclarationMatch::Unverified,
                Adoption::Unknown,
            ),
        ];
        assert_eq!(table.len(), 16);
        for (coverage, declaration_match, expected) in table {
            assert_eq!(
                classify_source(coverage, declaration_match),
                expected,
                "{coverage:?} + {declaration_match:?}"
            );
        }
    }

    #[test]
    fn non_complete_coverage_never_yields_unmanaged() {
        for coverage in [
            SourceCoverage::Partial,
            SourceCoverage::Failed,
            SourceCoverage::Unobserved,
        ] {
            for declaration_match in [
                DeclarationMatch::Exact,
                DeclarationMatch::Ambiguous,
                DeclarationMatch::Unverified,
                DeclarationMatch::None,
            ] {
                assert_ne!(
                    classify_source(coverage, declaration_match),
                    Adoption::Unmanaged,
                    "{coverage:?} must block unmanaged"
                );
            }
        }
    }

    #[test]
    fn adopted_requires_exact_match_under_complete_coverage() {
        for declaration_match in [
            DeclarationMatch::Ambiguous,
            DeclarationMatch::Unverified,
            DeclarationMatch::None,
        ] {
            assert_ne!(
                classify_source(SourceCoverage::Complete, declaration_match),
                Adoption::Adopted
            );
        }
        assert_eq!(
            classify_source(SourceCoverage::Complete, DeclarationMatch::Exact),
            Adoption::Adopted
        );
    }

    #[test]
    fn aggregate_across_sources() {
        let complete_none = SourceEvidence {
            coverage: SourceCoverage::Complete,
            declaration_match: DeclarationMatch::None,
        };
        let complete_exact = SourceEvidence {
            coverage: SourceCoverage::Complete,
            declaration_match: DeclarationMatch::Exact,
        };
        let complete_ambiguous = SourceEvidence {
            coverage: SourceCoverage::Complete,
            declaration_match: DeclarationMatch::Ambiguous,
        };
        let complete_unverified = SourceEvidence {
            coverage: SourceCoverage::Complete,
            declaration_match: DeclarationMatch::Unverified,
        };
        let failed_none = SourceEvidence {
            coverage: SourceCoverage::Failed,
            declaration_match: DeclarationMatch::None,
        };
        let partial_exact = SourceEvidence {
            coverage: SourceCoverage::Partial,
            declaration_match: DeclarationMatch::Exact,
        };

        assert_eq!(classify_resource(&[]), Adoption::Unknown);
        assert_eq!(classify_resource(&[complete_exact]), Adoption::Adopted);
        assert_eq!(
            classify_resource(&[complete_exact, complete_none]),
            Adoption::Adopted
        );
        assert_eq!(
            classify_resource(&[complete_none, complete_none]),
            Adoption::Unmanaged
        );
        assert_eq!(
            classify_resource(&[complete_none, failed_none]),
            Adoption::Unknown
        );
        assert_eq!(
            classify_resource(&[complete_none, partial_exact]),
            Adoption::Unknown
        );
        assert_eq!(
            classify_resource(&[complete_none, complete_ambiguous]),
            Adoption::Unknown
        );
        assert_eq!(
            classify_resource(&[failed_none, complete_none]),
            Adoption::Unknown
        );
        assert_eq!(
            classify_resource(&[complete_none, complete_unverified]),
            Adoption::Unknown
        );
    }

    #[test]
    fn valid_case_then_adverse_case_preserves_results() {
        let adopted =
            classify_resource_from_declarations(SourceCoverage::Complete, &[Decision::Linked]);
        assert_eq!(adopted, Adoption::Adopted);

        let unknown =
            classify_resource_from_declarations(SourceCoverage::Failed, &[Decision::NoMatch]);
        assert_eq!(unknown, Adoption::Unknown);

        let unmanaged =
            classify_resource_from_declarations(SourceCoverage::Complete, &[Decision::NoMatch]);
        assert_eq!(unmanaged, Adoption::Unmanaged);

        assert_eq!(
            classify_resource_from_declarations(SourceCoverage::Complete, &[Decision::Linked]),
            Adoption::Adopted
        );
        assert_eq!(
            classify_resource_from_declarations(SourceCoverage::Failed, &[Decision::NoMatch]),
            Adoption::Unknown
        );
    }

    #[test]
    fn declaration_reduction_preserves_exact_and_prioritizes_adverse_matches() {
        assert_eq!(
            classify_resource_from_declarations(
                SourceCoverage::Complete,
                &[Decision::Linked, Decision::NoMatch]
            ),
            Adoption::Adopted
        );
        assert_eq!(
            classify_resource_from_declarations(
                SourceCoverage::Complete,
                &[Decision::NoMatch, Decision::Ambiguous]
            ),
            Adoption::Unknown
        );
        assert_eq!(
            classify_resource_from_declarations(
                SourceCoverage::Complete,
                &[Decision::NoMatch, Decision::AmbiguousMapping]
            ),
            Adoption::Unknown
        );
        assert_eq!(
            classify_resource_from_declarations(
                SourceCoverage::Complete,
                &[
                    Decision::Missing,
                    Decision::Unsupported,
                    Decision::Incomplete
                ]
            ),
            Adoption::Unknown
        );
        assert_eq!(
            classify_resource_from_declarations(SourceCoverage::Complete, &[Decision::Incomplete]),
            Adoption::Unknown
        );
        assert_eq!(
            classify_resource_from_declarations(SourceCoverage::Complete, &[Decision::Unsupported]),
            Adoption::Unknown
        );
        assert_eq!(
            classify_resource_from_declarations(SourceCoverage::Complete, &[Decision::Missing]),
            Adoption::Unknown
        );
        assert_eq!(
            classify_resource_from_declarations(SourceCoverage::Complete, &[Decision::NoMatch]),
            Adoption::Unmanaged
        );
        assert_eq!(
            classify_resource_from_declarations(
                SourceCoverage::Complete,
                &[Decision::NoMatch, Decision::Missing]
            ),
            Adoption::Unknown
        );
    }

    #[test]
    fn consumer_pipeline_classifies_real_matched_identities() {
        use crate::iac::cloudformation_matching::{MatchedCfnDeclaration, RelationshipEvidence};
        use inventory_core::inventory::{AccountId, Kind, ResourceId};

        let region = region();
        let no_stacks: [crate::iac::cloudformation_stack::StackRecord; 0] = [];
        let complete = classify_stack_coverage(
            &region,
            StackListEvidence::Succeeded {
                pagination: PaginationOutcome::Exhausted,
                pages: 1,
                stacks: &no_stacks,
            },
        );
        let key = inventory_core::inventory::ResourceKey {
            account: AccountId::parse("111122223333").unwrap(),
            region: region.clone(),
            kind: Kind::parse("aws::ec2::instance").unwrap(),
            id: ResourceId::parse("i-1").unwrap(),
        };
        let declarations = crate::iac::cloudformation_resources::parse_template(
            br#"{"Resources":{"Logical":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-1"}}}"#,
        )
        .unwrap();
        let declaration = declarations.get(0).cloned().unwrap();
        let linked = MatchedCfnDeclaration {
            declaration: declaration.clone(),
            identity: DeclarationIdentity::Linked(key),
            relationship: RelationshipEvidence::Verified,
            source_artifact: None,
            template_path: None,
        };
        let unresolved = |reason| MatchedCfnDeclaration {
            declaration: declaration.clone(),
            identity: DeclarationIdentity::Unresolved(reason),
            relationship: RelationshipEvidence::NotVerified,
            source_artifact: None,
            template_path: None,
        };
        assert_eq!(
            classify_cloudformation_resource(&complete, &[linked.clone()]),
            Adoption::Adopted
        );
        assert_eq!(
            classify_cloudformation_resource(
                &complete,
                &[unresolved(UnresolvedReason::MissingPhysicalId)],
            ),
            Adoption::Unknown
        );
        assert_eq!(
            classify_cloudformation_resource(
                &complete,
                &[unresolved(UnresolvedReason::AccountMismatch)],
            ),
            Adoption::Unknown
        );
        let not_verified = MatchedCfnDeclaration {
            relationship: RelationshipEvidence::NotVerified,
            ..linked
        };
        assert_eq!(
            classify_cloudformation_resource(&complete, &[not_verified]),
            Adoption::Unknown
        );
        assert_eq!(
            classify_cloudformation_resource(
                &complete,
                &[unresolved(UnresolvedReason::NoExactIdentity)],
            ),
            Adoption::Unmanaged
        );
        assert_eq!(
            classify_cloudformation_resource(&complete, &[]),
            Adoption::Unmanaged
        );
    }

    #[test]
    fn matched_stack_consumer_runs_matcher_and_preserves_relationship_gate() {
        use crate::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
        use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

        let region = Region::parse("us-east-1").unwrap();
        let key = ResourceKey {
            account: AccountId::parse("111122223333").unwrap(),
            region: region.clone(),
            kind: Kind::parse("aws::ec2::instance").unwrap(),
            id: ResourceId::parse("i-1").unwrap(),
        };
        let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: std::slice::from_ref(&key),
            edges: &[],
            evidence: &[],
        })
        .unwrap();
        let index = CfnInventoryIndex::build(&graph, &[]).unwrap();
        let stack = super::super::cloudformation_stack::parse_stack(
            &serde_json::json!({
                "StackId": "arn:aws:cloudformation:us-east-1:111122223333:stack/app/id",
                "StackStatus": "CREATE_COMPLETE"
            }),
            region.clone(),
        )
        .unwrap();
        let coverage = classify_stack_coverage(
            &region,
            StackListEvidence::Succeeded {
                pagination: PaginationOutcome::Exhausted,
                pages: 1,
                stacks: &[],
            },
        );
        let mappings = [CfnKindMapping::new("AWS::EC2::Instance", key.kind.clone()).unwrap()];
        let declarations = crate::iac::cloudformation_resources::parse_template(
            br#"{"Resources":{"App":{"Type":"AWS::EC2::Instance","PhysicalResourceId":"i-1"}}}"#,
        )
        .unwrap();
        let (matched, adoption) =
            match_and_classify_cloudformation(&index, &stack, &declarations, &mappings, &coverage)
                .unwrap();
        assert_eq!(matched.declarations.len(), 1);
        assert_eq!(adoption, Adoption::Unknown);
        assert_eq!(matched.adoption(&coverage), Adoption::Unknown);
    }

    #[test]
    fn cloudformation_boundary_complete_coverage_classifies_exact_match_as_adopted() {
        let region = region();
        let no_stacks: [crate::iac::cloudformation_stack::StackRecord; 0] = [];
        let coverage = classify_stack_coverage(
            &region,
            StackListEvidence::Succeeded {
                pagination: PaginationOutcome::Exhausted,
                pages: 1,
                stacks: &no_stacks,
            },
        );
        assert_eq!(
            SourceCoverage::from_cloudformation(&coverage),
            SourceCoverage::Complete
        );
        assert_eq!(
            classify_resource_from_declarations(
                SourceCoverage::from_cloudformation(&coverage),
                &[Decision::Linked]
            ),
            Adoption::Adopted
        );
        assert_eq!(
            classify_resource_from_declarations(
                SourceCoverage::from_cloudformation(&coverage),
                &[Decision::NoMatch]
            ),
            Adoption::Unmanaged
        );
    }

    #[test]
    fn stale_coverage_class_blocks_unmanaged_even_under_complete_state() {
        let region = region();
        let no_stacks: [crate::iac::cloudformation_stack::StackRecord; 0] = [];
        let fresh = classify_stack_coverage(
            &region,
            StackListEvidence::Succeeded {
                pagination: PaginationOutcome::Exhausted,
                pages: 1,
                stacks: &no_stacks,
            },
        );
        assert_eq!(
            fresh.coverage_class(),
            crate::evidence::fact::CoverageClass::Fresh
        );
        let stale = SourceCoverage::from_cloudformation_with_class(
            fresh.state(),
            crate::evidence::fact::CoverageClass::Stale,
        );
        assert_eq!(stale, SourceCoverage::Partial);
        assert_eq!(
            classify_resource_from_declarations(stale, &[Decision::NoMatch]),
            Adoption::Unknown
        );
        assert_ne!(
            classify_resource_from_declarations(stale, &[Decision::Linked]),
            Adoption::Adopted
        );
        for class in [
            crate::evidence::fact::CoverageClass::Stale,
            crate::evidence::fact::CoverageClass::Partial,
            crate::evidence::fact::CoverageClass::NoCoverage,
            crate::evidence::fact::CoverageClass::Unreadable,
        ] {
            let mapped =
                SourceCoverage::from_cloudformation_with_class(CoverageState::Complete, class);
            assert_ne!(
                classify_source(mapped, DeclarationMatch::None),
                Adoption::Unmanaged,
                "{class:?} under complete state must block unmanaged"
            );
        }
    }

    #[test]
    fn cloudformation_boundary_failed_and_unobserved_coverage_block_unmanaged() {
        let region = region();
        let no_stacks: [crate::iac::cloudformation_stack::StackRecord; 0] = [];

        let failed = classify_stack_coverage(&region, StackListEvidence::Failed);
        assert_eq!(
            SourceCoverage::from_cloudformation(&failed),
            SourceCoverage::Failed
        );
        assert_eq!(
            classify_resource_from_declarations(
                SourceCoverage::from_cloudformation(&failed),
                &[Decision::NoMatch]
            ),
            Adoption::Unknown
        );

        let truncated = classify_stack_coverage(
            &region,
            StackListEvidence::Succeeded {
                pagination: PaginationOutcome::Truncated,
                pages: 1,
                stacks: &no_stacks,
            },
        );
        assert_eq!(
            SourceCoverage::from_cloudformation(&truncated),
            SourceCoverage::Partial
        );
        assert_eq!(
            classify_resource_from_declarations(
                SourceCoverage::from_cloudformation(&truncated),
                &[Decision::NoMatch]
            ),
            Adoption::Unknown
        );

        let unobserved = classify_stack_coverage(&region, StackListEvidence::NotRequested);
        assert_eq!(
            SourceCoverage::from_cloudformation(&unobserved),
            SourceCoverage::Unobserved
        );
        assert_eq!(
            classify_resource_from_declarations(
                SourceCoverage::from_cloudformation(&unobserved),
                &[Decision::NoMatch]
            ),
            Adoption::Unknown
        );
    }

    #[test]
    fn terraform_boundary_maps_coverage_and_classifies() {
        let complete_state = concat!(
            r#"{"version":4,"serial":1,"lineage":"adoption-oracle","resources":[{"#,
            r#""mode":"managed","type":"aws_bucket","name":"b","#,
            r#""provider":"provider[\"registry.terraform.io/hashicorp/aws\"].east","#,
            r#""instances":[{"id":"b-1"}]}]}"#,
        );
        let complete =
            classify_state_source(StateFileEvidence::Readable(complete_state.as_bytes()));
        assert_eq!(
            SourceCoverage::from_terraform(&complete),
            SourceCoverage::Complete
        );
        assert_eq!(
            classify_resource(&[SourceEvidence {
                coverage: SourceCoverage::from_terraform(&complete),
                declaration_match: DeclarationMatch::Exact,
            }]),
            Adoption::Adopted
        );

        let broken = classify_state_source(StateFileEvidence::Readable(br#"{"version":4,"serial"#));
        assert_eq!(
            SourceCoverage::from_terraform(&broken),
            SourceCoverage::Failed
        );
        assert_eq!(
            classify_resource(&[SourceEvidence {
                coverage: SourceCoverage::from_terraform(&broken),
                declaration_match: DeclarationMatch::None,
            }]),
            Adoption::Unknown
        );

        let not_supplied = classify_state_source(StateFileEvidence::NotSupplied);
        assert_eq!(
            SourceCoverage::from_terraform(&not_supplied),
            SourceCoverage::Unobserved
        );
        assert_eq!(
            classify_resource(&[SourceEvidence {
                coverage: SourceCoverage::from_terraform(&not_supplied),
                declaration_match: DeclarationMatch::None,
            }]),
            Adoption::Unknown
        );
    }

    #[test]
    fn cloudformation_decision_bridge_covers_every_variant() {
        assert_eq!(
            DeclarationMatch::from_cloudformation_decision(Decision::Linked),
            DeclarationMatch::Exact
        );
        assert_eq!(
            DeclarationMatch::from_cloudformation_decision(Decision::Ambiguous),
            DeclarationMatch::Ambiguous
        );
        assert_eq!(
            DeclarationMatch::from_cloudformation_decision(Decision::AmbiguousMapping),
            DeclarationMatch::Ambiguous
        );
        assert_eq!(
            DeclarationMatch::from_cloudformation_decision(Decision::NoMatch),
            DeclarationMatch::None
        );
        assert_eq!(
            DeclarationMatch::from_cloudformation_decision(Decision::Incomplete),
            DeclarationMatch::Unverified
        );
        assert_eq!(
            DeclarationMatch::from_cloudformation_decision(Decision::Missing),
            DeclarationMatch::Unverified
        );
        assert_eq!(
            DeclarationMatch::from_cloudformation_decision(Decision::Unsupported),
            DeclarationMatch::Unverified
        );
    }
}
