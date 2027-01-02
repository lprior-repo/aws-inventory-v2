use inventory_core::inventory::ScopeOutcome;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScopeVerdict {
    Verified,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::reflect)]
pub enum BulkEvidenceState {
    Pending,
    Verified,
    Partial,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (account_matches && region_matches && parent_matches && operation_supports_kind),
))]
pub(crate) fn scope_matches_resource(
    account_matches: bool,
    region_matches: bool,
    parent_matches: bool,
    operation_supports_kind: bool,
) -> bool {
    account_matches && region_matches && parent_matches && operation_supports_kind
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (left@ == right@),))]
pub(crate) fn same_field_bytes(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len() && same_field_equal_length(left, right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(
    equal => requires left.len() == right.len(), ensures equal == (left@ == right@),
))]
fn same_field_equal_length(left: &[u8], right: &[u8]) -> bool {
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            left.len() == right.len(),
            index <= left.len(),
            forall|i: int| 0 <= i < index ==> left@[i] == right@[i],
        decreases left.len() - index,
    ))]
    while index < left.len() {
        if left.get(index) != right.get(index) {
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! { assert(left@ =~= right@); }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures
    equal == (left_field == right_field && left_kind@ == right_kind@),
))]
pub(crate) fn same_field_row(
    left_kind: &[u8],
    left_field: u32,
    right_kind: &[u8],
    right_field: u32,
) -> bool {
    left_field == right_field && same_field_bytes(left_kind, right_kind)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(merged => ensures
    match (left, right) {
        (BulkEvidenceState::Unknown, _) | (_, BulkEvidenceState::Unknown) => merged == BulkEvidenceState::Unknown,
        (BulkEvidenceState::Verified, _) | (_, BulkEvidenceState::Verified) => merged == BulkEvidenceState::Verified,
        (BulkEvidenceState::Partial, _) | (_, BulkEvidenceState::Partial) => merged == BulkEvidenceState::Partial,
        (BulkEvidenceState::Pending, BulkEvidenceState::Pending) => merged == BulkEvidenceState::Pending,
    },
))]
#[cfg_attr(flux, flux::sig(fn(left: BulkEvidenceState, right: BulkEvidenceState) -> BulkEvidenceState{v:
    v == if left == BulkEvidenceState::Unknown || right == BulkEvidenceState::Unknown {
        BulkEvidenceState::Unknown
    } else if left == BulkEvidenceState::Verified || right == BulkEvidenceState::Verified {
        BulkEvidenceState::Verified
    } else if left == BulkEvidenceState::Partial || right == BulkEvidenceState::Partial {
        BulkEvidenceState::Partial
    } else {
        BulkEvidenceState::Pending
    }
}))]
pub(crate) fn merge_coverage(
    left: BulkEvidenceState,
    right: BulkEvidenceState,
) -> BulkEvidenceState {
    match (left, right) {
        (BulkEvidenceState::Unknown, _) | (_, BulkEvidenceState::Unknown) => {
            BulkEvidenceState::Unknown
        }
        (BulkEvidenceState::Verified, _) | (_, BulkEvidenceState::Verified) => {
            BulkEvidenceState::Verified
        }
        (BulkEvidenceState::Partial, _) | (_, BulkEvidenceState::Partial) => {
            BulkEvidenceState::Partial
        }
        (BulkEvidenceState::Pending, BulkEvidenceState::Pending) => BulkEvidenceState::Pending,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(requested => ensures
    match coverage {
        BulkEvidenceState::Verified => !requested,
        BulkEvidenceState::Pending | BulkEvidenceState::Partial | BulkEvidenceState::Unknown => requested,
    },
))]
#[cfg_attr(flux, flux::sig(fn(coverage: BulkEvidenceState) -> bool[coverage != BulkEvidenceState::Verified]))]
pub(crate) fn needs_target(coverage: BulkEvidenceState) -> bool {
    match coverage {
        BulkEvidenceState::Verified => false,
        BulkEvidenceState::Pending | BulkEvidenceState::Partial | BulkEvidenceState::Unknown => {
            true
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(verdict => ensures
    match outcome {
        ScopeOutcome::Complete => verdict == ScopeVerdict::Verified,
        ScopeOutcome::Partial | ScopeOutcome::Inaccessible | ScopeOutcome::Unsupported
            | ScopeOutcome::Failed | ScopeOutcome::Unobserved => verdict == ScopeVerdict::Unknown,
    },
))]
pub(crate) fn scope_verdict(outcome: ScopeOutcome) -> ScopeVerdict {
    match outcome {
        ScopeOutcome::Complete => ScopeVerdict::Verified,
        ScopeOutcome::Partial
        | ScopeOutcome::Inaccessible
        | ScopeOutcome::Unsupported
        | ScopeOutcome::Failed
        | ScopeOutcome::Unobserved => ScopeVerdict::Unknown,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(ready => ensures
    ready ==> (!pending && !unknown && !targeted),
    (!pending && !unknown && !targeted) ==> ready,
))]
#[cfg_attr(flux, flux::sig(fn(pending: bool, unknown: bool, targeted: bool) -> bool[!pending && !unknown && !targeted]))]
pub(crate) fn publication_ready(pending: bool, unknown: bool, targeted: bool) -> bool {
    !pending && !unknown && !targeted
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(state => ensures
    match state {
        super::PublicationState::Ready => !pending && !unknown && !targeted,
        super::PublicationState::Unknown => unknown,
        super::PublicationState::Pending => !unknown && (pending || targeted),
    },
))]
pub(crate) fn publication_outcome(
    pending: bool,
    unknown: bool,
    targeted: bool,
) -> super::PublicationState {
    if publication_ready(pending, unknown, targeted) {
        super::PublicationState::Ready
    } else if unknown {
        super::PublicationState::Unknown
    } else {
        super::PublicationState::Pending
    }
}

#[cfg(kani)]
mod proofs {
    use super::{
        BulkEvidenceState, ScopeVerdict, merge_coverage, needs_target, publication_ready,
        scope_verdict,
    };
    use inventory_core::inventory::{
        AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
        ServiceId,
    };
    use inventory_core::record::FieldId;

    struct Catalog;

    impl super::super::OperationKinds for Catalog {
        fn supports(&self, scope: &ScopeKey, kind: &Kind) -> bool {
            scope.service().as_str() == "s3"
                && matches!(
                    scope.operation().as_str(),
                    "ListBuckets" | "GetBucketPolicy" | "GetBucketAcl" | "GetBucketLocation"
                )
                && kind.as_str() == "aws::s3::Bucket"
        }
    }

    fn bucket_field(field: FieldId) -> super::super::FieldRequirement {
        super::super::FieldRequirement::new(Kind::parse("aws::s3::Bucket").unwrap(), field)
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn raw_scope_outcomes_reach_the_conservative_verdict() {
        for (outcome, expected) in [
            (ScopeOutcome::Complete, ScopeVerdict::Verified),
            (ScopeOutcome::Partial, ScopeVerdict::Unknown),
            (ScopeOutcome::Inaccessible, ScopeVerdict::Unknown),
            (ScopeOutcome::Unsupported, ScopeVerdict::Unknown),
            (ScopeOutcome::Failed, ScopeVerdict::Unknown),
            (ScopeOutcome::Unobserved, ScopeVerdict::Unknown),
        ] {
            let verdict = scope_verdict(outcome);
            assert_eq!(verdict, expected);
            if outcome == ScopeOutcome::Unsupported {
                kani::cover!(
                    verdict == ScopeVerdict::Unknown,
                    "unsupported raw scope remains unknown"
                );
            }
            if outcome == ScopeOutcome::Complete {
                kani::cover!(
                    verdict == ScopeVerdict::Verified,
                    "complete raw scope remains verified"
                );
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(64)]
    fn production_planner_rejects_bulk_scope_for_another_account() {
        use super::super::{
            BulkField, BulkFieldStatus, PlanError, RuleRequirements, SelectedResource,
            compile_requests,
        };

        let resource = ResourceKey {
            account: AccountId::parse("123456789012").unwrap(),
            region: Region::parse("us-east-1").unwrap(),
            kind: Kind::parse("aws::s3::Bucket").unwrap(),
            id: ResourceId::parse("bucket-a").unwrap(),
        };
        let own_operation = ScopeKey::new(
            AccountId::parse("123456789012").unwrap(),
            Region::parse("us-east-1").unwrap(),
            ServiceId::parse("s3").unwrap(),
            OperationId::parse("ListBuckets").unwrap(),
            None,
        )
        .unwrap();
        let foreign_operation = ScopeKey::new(
            AccountId::parse("210987654321").unwrap(),
            Region::parse("us-east-1").unwrap(),
            ServiceId::parse("s3").unwrap(),
            OperationId::parse("ListBuckets").unwrap(),
            None,
        )
        .unwrap();
        let required = FieldId::new(1).unwrap();
        let rules = [RuleRequirements {
            rule_id: "account-bound",
            fields: &[bucket_field(required)],
            operations: &[own_operation, foreign_operation.clone()],
            details: &[],
        }];
        let selected = [SelectedResource {
            key: &resource,
            eligibility: super::super::ResourceEligibility::Eligible,
        }];
        let bulk = [BulkField {
            resource: &resource,
            field: required,
            status: BulkFieldStatus::Verified,
            source_scope: &foreign_operation,
        }];

        assert_eq!(
            compile_requests(&Catalog, &rules, &selected, &[], &bulk),
            Err(PlanError::IncompatibleBulkScope)
        );
        kani::cover!(true, "cross-account bulk evidence is rejected");
    }

    #[kani::proof]
    #[kani::unwind(64)]
    fn default_resource_plan_remains_ready_without_eligible_field_expansion() {
        use super::super::{
            PublicationState, ResourceEligibility, RuleRequirements, ScopeEvidence,
            SelectedResource, compile_requests,
        };

        let resource = ResourceKey {
            account: AccountId::parse("123456789012").unwrap(),
            region: Region::parse("us-east-1").unwrap(),
            kind: Kind::parse("aws::s3::Bucket").unwrap(),
            id: ResourceId::parse("default-bucket").unwrap(),
        };
        let operation = ScopeKey::new(
            AccountId::parse("123456789012").unwrap(),
            Region::parse("us-east-1").unwrap(),
            ServiceId::parse("s3").unwrap(),
            OperationId::parse("ListBuckets").unwrap(),
            None,
        )
        .unwrap();
        let required = FieldId::new(1).unwrap();
        let rules = [RuleRequirements {
            rule_id: "default",
            fields: &[bucket_field(required)],
            operations: std::slice::from_ref(&operation),
            details: &[],
        }];
        let selected = [SelectedResource {
            key: &resource,
            eligibility: super::super::ResourceEligibility::Default,
        }];
        let evidence = [ScopeEvidence {
            scope: &operation,
            outcome: ScopeOutcome::Complete,
        }];

        let plan = compile_requests(&Catalog, &rules, &selected, &evidence, &[]).unwrap();
        assert_eq!(plan.fields, [bucket_field(required)]);
        assert_eq!(plan.operations, [&operation]);
        assert_eq!(plan.resources[0].eligibility, ResourceEligibility::Default);
        assert!(plan.field_coverage.is_empty());
        assert!(plan.targeted.is_empty());
        assert_eq!(plan.publication, PublicationState::Ready);
        kani::cover!(
            plan.publication == PublicationState::Ready,
            "default resource plan remains publishable"
        );
    }

    #[kani::proof]
    #[kani::unwind(128)]
    fn selected_rule_union_and_unsupported_transition_use_the_production_planner() {
        use super::super::{
            BulkField, BulkFieldStatus, DetailNeed, PublicationState, ResourceEligibility,
            RuleRequirements, ScopeEvidence, SelectedResource, compile_requests,
        };

        let resource = ResourceKey {
            account: AccountId::parse("123456789012").unwrap(),
            region: Region::parse("us-east-1").unwrap(),
            kind: Kind::parse("aws::s3::Bucket").unwrap(),
            id: ResourceId::parse("bucket-a").unwrap(),
        };
        let listing = ScopeKey::new(
            AccountId::parse("123456789012").unwrap(),
            Region::parse("us-east-1").unwrap(),
            ServiceId::parse("s3").unwrap(),
            OperationId::parse("ListBuckets").unwrap(),
            None,
        )
        .unwrap();
        let policy = ScopeKey::new(
            AccountId::parse("123456789012").unwrap(),
            Region::parse("us-east-1").unwrap(),
            ServiceId::parse("s3").unwrap(),
            OperationId::parse("GetBucketPolicy").unwrap(),
            None,
        )
        .unwrap();
        let acl = ScopeKey::new(
            AccountId::parse("123456789012").unwrap(),
            Region::parse("us-east-1").unwrap(),
            ServiceId::parse("s3").unwrap(),
            OperationId::parse("GetBucketAcl").unwrap(),
            None,
        )
        .unwrap();
        let fallback = ScopeKey::new(
            AccountId::parse("123456789012").unwrap(),
            Region::parse("us-east-1").unwrap(),
            ServiceId::parse("s3").unwrap(),
            OperationId::parse("GetBucketLocation").unwrap(),
            None,
        )
        .unwrap();
        let f1 = FieldId::new(1).unwrap();
        let f2 = FieldId::new(2).unwrap();
        let f3 = FieldId::new(3).unwrap();
        let rule_a_fields = [f1, f2].map(bucket_field);
        let rule_a_operations = [listing.clone(), policy.clone()];
        let rule_b_fields = [
            bucket_field(f2),
            bucket_field(f3),
            super::super::FieldRequirement::new(
                Kind::parse("AWS::ApiGateway::RestApi").unwrap(),
                f2,
            ),
        ];
        let rule_b_operations = [policy.clone(), acl.clone()];
        let rules = [
            RuleRequirements {
                rule_id: "first",
                fields: &rule_a_fields,
                operations: &rule_a_operations,
                details: &[DetailNeed {
                    rule_id: "first",
                    resource: &resource,
                    field: f1,
                    operation: &fallback,
                }],
            },
            RuleRequirements {
                rule_id: "second",
                fields: &rule_b_fields,
                operations: &rule_b_operations,
                details: &[],
            },
        ];
        let selected = [SelectedResource {
            key: &resource,
            eligibility: ResourceEligibility::Eligible,
        }];
        let mut scope_evidence = [
            ScopeEvidence {
                scope: &listing,
                outcome: ScopeOutcome::Complete,
            },
            ScopeEvidence {
                scope: &policy,
                outcome: ScopeOutcome::Complete,
            },
            ScopeEvidence {
                scope: &acl,
                outcome: ScopeOutcome::Complete,
            },
            ScopeEvidence {
                scope: &fallback,
                outcome: ScopeOutcome::Complete,
            },
        ];
        let adverse: bool = kani::any();
        let bulk_fields = [
            BulkField {
                resource: &resource,
                field: f1,
                status: BulkFieldStatus::Verified,
                source_scope: &listing,
            },
            BulkField {
                resource: &resource,
                field: f2,
                status: BulkFieldStatus::Verified,
                source_scope: &policy,
            },
            BulkField {
                resource: &resource,
                field: f3,
                status: BulkFieldStatus::Verified,
                source_scope: &acl,
            },
        ];

        let accepted =
            compile_requests(&Catalog, &rules, &selected, &scope_evidence, &bulk_fields).unwrap();
        let mut expected_fields = vec![
            bucket_field(f1),
            bucket_field(f2),
            bucket_field(f3),
            super::super::FieldRequirement::new(
                Kind::parse("AWS::ApiGateway::RestApi").unwrap(),
                f2,
            ),
        ];
        expected_fields.sort_unstable();
        assert_eq!(accepted.fields, expected_fields);
        let mut expected_operations = vec![&listing, &policy, &acl];
        expected_operations.sort_unstable();
        assert_eq!(accepted.operations, expected_operations);
        assert_eq!(accepted.scopes.len(), 4);
        assert!(accepted.scopes.iter().any(|item| item.scope == &fallback));
        assert!(accepted.targeted.is_empty());
        assert_eq!(accepted.publication, PublicationState::Ready);
        kani::cover!(
            accepted.publication == PublicationState::Ready,
            "complete non-identical rules publish their exact union"
        );
        drop(accepted);

        scope_evidence[1].outcome = if adverse {
            ScopeOutcome::Unsupported
        } else {
            ScopeOutcome::Complete
        };
        let next =
            compile_requests(&Catalog, &rules, &selected, &scope_evidence, &bulk_fields).unwrap();
        assert_eq!(next.fields, expected_fields);
        assert_eq!(next.operations, expected_operations);
        assert!(next.scopes.iter().any(|item| item.scope == &fallback));
        if adverse {
            assert_eq!(next.publication, PublicationState::Unknown);
            assert!(next.targeted.is_empty());
            assert!(
                next.bulk_fields
                    .iter()
                    .any(|item| { item.field == f2 && item.state == BulkEvidenceState::Unknown })
            );
            kani::cover!(
                next.publication == PublicationState::Unknown,
                "unsupported result after accepted plan cannot retain successful publication"
            );
        } else {
            assert_eq!(next.publication, PublicationState::Ready);
            kani::cover!(
                next.publication == PublicationState::Ready,
                "repeated complete plan preserves publication"
            );
        }
    }

    #[kani::proof]
    fn publication_requires_complete_known_evidence_without_targeted_reads() {
        let pending: bool = kani::any();
        let unknown: bool = kani::any();
        let targeted: bool = kani::any();
        let ready = publication_ready(pending, unknown, targeted);
        if ready {
            assert!(!pending);
            assert!(!unknown);
            assert!(!targeted);
            kani::cover!(ready, "complete evidence can publish");
        }
        if !pending && !unknown && !targeted {
            assert!(ready);
        }
        kani::cover!(pending && !ready, "pending evidence blocks publication");
        kani::cover!(unknown && !ready, "adverse evidence blocks publication");
        kani::cover!(targeted && !ready, "uncovered details block publication");
    }

    #[kani::proof]
    fn verified_detail_resolves_partial_coverage_but_not_contradictions() {
        let left: BulkEvidenceState = kani::any();
        let right: BulkEvidenceState = kani::any();
        let merged = merge_coverage(left, right);
        if left == BulkEvidenceState::Verified || right == BulkEvidenceState::Verified {
            kani::cover!(
                left == BulkEvidenceState::Partial,
                "detail resolves a partial listing"
            );
        }
        assert_eq!(merged, proof_merge_expectation(left, right));
        kani::cover!(
            merged == BulkEvidenceState::Unknown,
            "unknown source blocks field coverage"
        );
        kani::cover!(
            merged == BulkEvidenceState::Partial,
            "partial source blocks field coverage"
        );
        kani::cover!(
            merged == BulkEvidenceState::Pending,
            "missing source blocks field coverage"
        );
    }

    #[kani::proof]
    fn verified_bulk_field_is_reused_and_other_states_request_detail() {
        let coverage: BulkEvidenceState = kani::any();
        let targeted = needs_target(coverage);
        match coverage {
            BulkEvidenceState::Verified => {
                assert!(!targeted);
                kani::cover!(true, "verified bulk field is reused");
            }
            BulkEvidenceState::Pending => {
                assert!(targeted);
                kani::cover!(true, "pending bulk field requests detail");
            }
            BulkEvidenceState::Partial => {
                assert!(targeted);
                kani::cover!(true, "partial bulk field requests detail");
            }
            BulkEvidenceState::Unknown => {
                assert!(targeted);
                kani::cover!(true, "unknown bulk field requests detail");
            }
        }
    }

    fn proof_merge_expectation(
        left: BulkEvidenceState,
        right: BulkEvidenceState,
    ) -> BulkEvidenceState {
        if left == BulkEvidenceState::Unknown || right == BulkEvidenceState::Unknown {
            return BulkEvidenceState::Unknown;
        }
        if left == BulkEvidenceState::Verified || right == BulkEvidenceState::Verified {
            return BulkEvidenceState::Verified;
        }
        if left == BulkEvidenceState::Partial || right == BulkEvidenceState::Partial {
            return BulkEvidenceState::Partial;
        }
        BulkEvidenceState::Pending
    }

    #[kani::proof]
    fn unsupported_scope_can_never_be_verified() {
        for (outcome, expected) in [
            (ScopeOutcome::Complete, ScopeVerdict::Verified),
            (ScopeOutcome::Partial, ScopeVerdict::Unknown),
            (ScopeOutcome::Inaccessible, ScopeVerdict::Unknown),
            (ScopeOutcome::Unsupported, ScopeVerdict::Unknown),
            (ScopeOutcome::Failed, ScopeVerdict::Unknown),
            (ScopeOutcome::Unobserved, ScopeVerdict::Unknown),
        ] {
            let verdict = scope_verdict(outcome);
            assert_eq!(verdict, expected);
            if outcome == ScopeOutcome::Unsupported {
                kani::cover!(
                    verdict == ScopeVerdict::Unknown,
                    "unsupported API remains unknown"
                );
            }
            if outcome == ScopeOutcome::Complete {
                kani::cover!(
                    verdict == ScopeVerdict::Verified,
                    "complete API remains verified"
                );
            }
        }
    }
}
