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

use inventory_assessment::evidence::e02::{
    BulkConflictReason, BulkEvidenceState, BulkField, BulkFieldStatus, DetailNeed,
    FieldRequirement, MAX_BULK_FIELDS, MAX_DETAIL_NEEDS, MAX_FIELDS, MAX_OPERATIONS, MAX_RESOURCES,
    MAX_RULE_ID_BYTES, MAX_RULES, MAX_SCOPE_EVIDENCE, PlanError, PublicationState,
    ResourceEligibility, RuleRequirements, ScopeEvidence, ScopeState, SelectedResource,
    UnknownReason, compile_requests,
};
use inventory_core::{
    inventory::{
        AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
        ServiceId,
    },
    record::FieldId,
};
use proptest::prelude::*;

struct Catalog;

impl inventory_assessment::evidence::e02::OperationKinds for Catalog {
    fn supports(&self, scope: &ScopeKey, kind: &Kind) -> bool {
        matches!(
            (
                scope.service().as_str(),
                scope.operation().as_str(),
                kind.as_str()
            ),
            (
                "s3",
                "ListBuckets" | "GetBucketPolicy" | "GetBucketAcl",
                "aws::s3::Bucket"
            ) | ("api-gateway", "GetRestApis", "AWS::ApiGateway::RestApi")
        )
    }
}

fn resource(id: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("fixed account is valid"),
        region: Region::parse("us-east-1").expect("fixed region is valid"),
        kind: Kind::parse("aws::s3::Bucket").expect("fixed resource kind is valid"),
        id: ResourceId::parse(id).expect("test resource ID is valid"),
    }
}

fn scope(service: &str, operation: &str) -> ScopeKey {
    ScopeKey::new(
        AccountId::parse("123456789012").expect("fixed account is valid"),
        Region::parse("us-east-1").expect("fixed region is valid"),
        ServiceId::parse(service).expect("test service is valid"),
        OperationId::parse(operation).expect("test operation is valid"),
        None,
    )
    .expect("test scope is valid")
}

fn required(id: FieldId) -> FieldRequirement {
    FieldRequirement::new(
        Kind::parse("aws::s3::Bucket").expect("valid bucket kind"),
        id,
    )
}

fn field(value: u32) -> FieldId {
    FieldId::new(value).expect("test field ID is nonzero")
}

#[test]
fn shared_field_is_requested_once_and_bulk_result_suppresses_targeted_read() {
    let bucket = resource("bucket-a");
    let listing = scope("s3", "ListBuckets");
    let describe = scope("s3", "GetBucketPolicy");
    let f_name = field(1);
    let f_policy = field(2);
    let f_extra = field(3);
    let inventory = scope("s3", "GetBucketAcl");
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let evidence = [ScopeEvidence {
        scope: &listing,
        outcome: ScopeOutcome::Complete,
    }];
    let bulk = [
        BulkField {
            resource: &bucket,
            field: f_name,
            status: BulkFieldStatus::Verified,
            source_scope: &listing,
        },
        BulkField {
            resource: &bucket,
            field: f_name,
            status: BulkFieldStatus::Verified,
            source_scope: &listing,
        },
    ];
    let detail_a = [
        DetailNeed {
            rule_id: "cost",
            resource: &bucket,
            field: f_name,
            operation: &describe,
        },
        DetailNeed {
            rule_id: "cost",
            resource: &bucket,
            field: f_policy,
            operation: &describe,
        },
    ];
    let detail_b = [DetailNeed {
        rule_id: "security",
        resource: &bucket,
        field: f_policy,
        operation: &describe,
    }];
    let rules = [
        RuleRequirements {
            rule_id: "cost",
            fields: &[required(f_name), required(f_policy)],
            operations: &[listing.clone(), describe.clone()],
            details: &detail_a,
        },
        RuleRequirements {
            rule_id: "security",
            fields: &[required(f_policy), required(f_extra)],
            operations: &[describe.clone(), inventory.clone()],
            details: &detail_b,
        },
    ];

    let first = compile_requests(&Catalog, &rules, &selected, &evidence, &bulk).unwrap();
    let second = compile_requests(&Catalog, &rules, &selected, &evidence, &bulk).unwrap();
    let reverse_rules = [rules[1], rules[0]];
    let reverse = compile_requests(&Catalog, &reverse_rules, &selected, &evidence, &bulk).unwrap();
    assert_eq!(first.fields, [f_name, f_policy, f_extra].map(required));
    assert_eq!(first, second);
    assert_eq!(first, reverse);
    let mut expected_operations = vec![&listing, &describe, &inventory];
    expected_operations.sort_unstable();
    assert_eq!(first.operations, expected_operations);
    assert_eq!(first.bulk_fields.len(), 1);
    assert_eq!(first.bulk_fields[0].state, BulkEvidenceState::Verified);
    assert_eq!(first.targeted.len(), 1);
    assert_eq!(first.targeted[0].field, f_policy);
    assert_eq!(first.targeted[0].source_rules, vec!["cost", "security"]);
    assert_eq!(first.publication, PublicationState::Pending);
}

#[test]
fn runtime_catalog_accepts_api_gateway_bulk_evidence_for_its_emitted_kind()
-> Result<(), Box<dyn std::error::Error>> {
    use inventory_core::catalog::runtime::RuntimeCatalog;

    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let api = ResourceKey {
        kind: Kind::parse("AWS::ApiGateway::RestApi")?,
        ..resource("api-a")
    };
    let operation = scope("api-gateway", "GetRestApis");
    let f = field(1);
    let selected = [SelectedResource {
        key: &api,
        eligibility: ResourceEligibility::Eligible,
    }];
    let rules = [RuleRequirements {
        rule_id: "api-inventory",
        fields: &[FieldRequirement::new(api.kind.clone(), f)],
        operations: std::slice::from_ref(&operation),
        details: &[],
    }];
    let evidence = [ScopeEvidence {
        scope: &operation,
        outcome: ScopeOutcome::Complete,
    }];
    let bulk = [BulkField {
        resource: &api,
        field: f,
        status: BulkFieldStatus::Verified,
        source_scope: &operation,
    }];

    let plan = compile_requests(&catalog, &rules, &selected, &evidence, &bulk)?;
    assert_eq!(plan.fields, [FieldRequirement::new(api.kind.clone(), f)]);
    assert_eq!(plan.operations, [&operation]);
    assert_eq!(plan.field_coverage[0].state, BulkEvidenceState::Verified);
    assert_eq!(plan.publication, PublicationState::Ready);
    Ok(())
}

#[test]
fn optional_adverse_scope_blocks_only_the_missing_input() {
    let bucket = resource("bucket");
    let list = scope("s3", "ListBuckets");
    let policy = scope("s3", "GetBucketPolicy");
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let f = field(1);
    let details = [DetailNeed {
        rule_id: "r",
        resource: &bucket,
        field: f,
        operation: &policy,
    }];
    let rules = [RuleRequirements {
        rule_id: "r",
        fields: &[required(f)],
        operations: std::slice::from_ref(&list),
        details: &details,
    }];
    let scopes = [
        ScopeEvidence {
            scope: &list,
            outcome: ScopeOutcome::Complete,
        },
        ScopeEvidence {
            scope: &policy,
            outcome: ScopeOutcome::Unsupported,
        },
    ];
    let bulk = [BulkField {
        resource: &bucket,
        field: f,
        status: BulkFieldStatus::Verified,
        source_scope: &list,
    }];
    let covered = compile_requests(&Catalog, &rules, &selected, &scopes, &bulk).unwrap();
    assert_eq!(covered.publication, PublicationState::Ready);
    assert_eq!(covered.operations, [&list]);
    assert_eq!(covered.scopes.len(), 2);
    assert!(covered.scopes.iter().any(|item| item.scope == &policy));
    assert!(covered.targeted.is_empty());
    let missing = compile_requests(&Catalog, &rules, &selected, &scopes, &[]).unwrap();
    assert_eq!(missing.publication, PublicationState::Unknown);
    assert!(missing.targeted.is_empty());
}

#[test]
fn unsupported_api_after_valid_evidence_becomes_unknown_without_partial_publication() {
    let bucket = resource("bucket-a");
    let list = scope("s3", "ListBuckets");
    let unsupported = scope("s3", "GetBucketPolicy");
    let shared = field(1);
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let bulk = [
        BulkField {
            resource: &bucket,
            field: shared,
            status: BulkFieldStatus::Verified,
            source_scope: &list,
        },
        BulkField {
            resource: &bucket,
            field: shared,
            status: BulkFieldStatus::Verified,
            source_scope: &unsupported,
        },
    ];
    let details = [DetailNeed {
        rule_id: "rule",
        resource: &bucket,
        field: shared,
        operation: &unsupported,
    }];
    let rules = [RuleRequirements {
        rule_id: "rule",
        fields: &[required(shared)],
        operations: &[list.clone(), unsupported.clone()],
        details: &details,
    }];
    let valid = [
        ScopeEvidence {
            scope: &list,
            outcome: ScopeOutcome::Complete,
        },
        ScopeEvidence {
            scope: &unsupported,
            outcome: ScopeOutcome::Complete,
        },
    ];
    let pending = compile_requests(&Catalog, &rules, &selected, &valid[..1], &bulk).unwrap();
    assert!(
        pending
            .scopes
            .iter()
            .any(|s| s.scope == &list && s.state == ScopeState::Verified)
    );
    assert!(
        pending
            .scopes
            .iter()
            .any(|s| s.scope == &unsupported && s.state == ScopeState::Pending)
    );
    assert_eq!(pending.publication, PublicationState::Pending);
    let valid_plan = compile_requests(&Catalog, &rules, &selected, &valid, &bulk).unwrap();
    assert_eq!(valid_plan.publication, PublicationState::Ready);
    assert!(valid_plan.targeted.is_empty());
    assert_eq!(
        compile_requests(&Catalog, &rules, &selected, &valid, &bulk).unwrap(),
        valid_plan
    );

    let rejected = [
        ScopeEvidence {
            scope: &list,
            outcome: ScopeOutcome::Complete,
        },
        ScopeEvidence {
            scope: &unsupported,
            outcome: ScopeOutcome::Unsupported,
        },
    ];
    let adverse_plan = compile_requests(&Catalog, &rules, &selected, &rejected, &bulk).unwrap();
    assert!(
        adverse_plan
            .scopes
            .iter()
            .any(|s| s.scope == &list && s.state == ScopeState::Verified)
    );
    let failed = adverse_plan
        .scopes
        .iter()
        .find(|s| s.scope == &unsupported)
        .unwrap();
    assert_eq!(
        failed.state,
        ScopeState::Unknown {
            reason: UnknownReason::Unsupported,
            source: &unsupported
        }
    );
    assert_eq!(
        failed.evidence.map(|item| item.outcome),
        Some(ScopeOutcome::Unsupported)
    );
    assert_eq!(adverse_plan.publication, PublicationState::Unknown);
    assert!(adverse_plan.targeted.is_empty());
    assert!(adverse_plan.bulk_fields.iter().any(|item| {
        item.source_scope == &unsupported && item.state == BulkEvidenceState::Unknown
    }));
}

#[test]
fn complete_scope_with_only_default_resources_is_ready_without_uncovered_details() {
    let bucket = resource("default-bucket");
    let op = scope("s3", "ListBuckets");
    let f = field(1);
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Default,
    }];
    let rules = [RuleRequirements {
        rule_id: "inventory",
        fields: &[required(f)],
        operations: std::slice::from_ref(&op),
        details: &[],
    }];
    let evidence = [ScopeEvidence {
        scope: &op,
        outcome: ScopeOutcome::Complete,
    }];

    let plan = compile_requests(&Catalog, &rules, &selected, &evidence, &[]).unwrap();
    assert_eq!(plan.resources[0].eligibility, ResourceEligibility::Default);
    assert_eq!(plan.scopes[0].state, ScopeState::Verified);
    assert!(plan.targeted.is_empty());
    assert_eq!(plan.publication, PublicationState::Ready);
}

#[test]
fn eligible_resource_without_bulk_field_coverage_cannot_be_published_ready() {
    let bucket = resource("bucket-a");
    let op = scope("s3", "ListBuckets");
    let f = field(1);
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let rules = [RuleRequirements {
        rule_id: "rule",
        fields: &[required(f)],
        operations: std::slice::from_ref(&op),
        details: &[],
    }];
    let evidence = [ScopeEvidence {
        scope: &op,
        outcome: ScopeOutcome::Complete,
    }];

    let plan = compile_requests(&Catalog, &rules, &selected, &evidence, &[]).unwrap();
    assert_eq!(plan.field_coverage.len(), 1);
    assert_eq!(plan.field_coverage[0].state, BulkEvidenceState::Pending);
    assert!(plan.targeted.is_empty());
    assert_eq!(plan.publication, PublicationState::Pending);
}

#[test]
fn detail_and_bulk_evidence_cannot_cross_account_scope_boundaries() {
    let bucket = resource("bucket-a");
    let own_scope = scope("s3", "ListBuckets");
    let foreign_account = AccountId::parse("210987654321").expect("test account is valid");
    let foreign_scope = ScopeKey::new(
        foreign_account,
        Region::parse("us-east-1").expect("fixed region is valid"),
        ServiceId::parse("s3").expect("fixed service is valid"),
        OperationId::parse("ListBuckets").expect("fixed operation is valid"),
        None,
    )
    .expect("test scope is valid");
    let f = field(1);
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let detail = [DetailNeed {
        rule_id: "rule",
        resource: &bucket,
        field: f,
        operation: &foreign_scope,
    }];
    let detail_rules = [RuleRequirements {
        rule_id: "rule",
        fields: &[required(f)],
        operations: &[own_scope.clone(), foreign_scope.clone()],
        details: &detail,
    }];
    assert!(matches!(
        compile_requests(&Catalog, &detail_rules, &selected, &[], &[]),
        Err(PlanError::IncompatibleDetailScope)
    ));

    let bulk_rules = [RuleRequirements {
        rule_id: "rule",
        fields: &[required(f)],
        operations: &[own_scope, foreign_scope.clone()],
        details: &[],
    }];
    let bulk = [BulkField {
        resource: &bucket,
        field: f,
        status: BulkFieldStatus::Verified,
        source_scope: &foreign_scope,
    }];
    assert!(matches!(
        compile_requests(&Catalog, &bulk_rules, &selected, &[], &bulk),
        Err(PlanError::IncompatibleBulkScope)
    ));
}

#[test]
fn resource_scope_validation_preserves_global_scope_and_rejects_wrong_parent() {
    let bucket = resource("bucket-a");
    let other = resource("bucket-b");
    let f = field(1);
    let global = ScopeKey::new(
        bucket.account.clone(),
        Region::Global,
        ServiceId::parse("s3").expect("fixed service is valid"),
        OperationId::parse("ListBuckets").expect("fixed operation is valid"),
        None,
    )
    .expect("global scope is valid");
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let rules = [RuleRequirements {
        rule_id: "rule",
        fields: &[required(f)],
        operations: std::slice::from_ref(&global),
        details: &[],
    }];
    let evidence = [ScopeEvidence {
        scope: &global,
        outcome: ScopeOutcome::Complete,
    }];
    let bulk = [BulkField {
        resource: &bucket,
        field: f,
        status: BulkFieldStatus::Verified,
        source_scope: &global,
    }];
    let plan = compile_requests(&Catalog, &rules, &selected, &evidence, &bulk).unwrap();
    assert_eq!(plan.bulk_fields[0].state, BulkEvidenceState::Verified);
    assert_eq!(plan.publication, PublicationState::Ready);

    let wrong_parent = ScopeKey::new(
        bucket.account.clone(),
        bucket.region.clone(),
        ServiceId::parse("s3").expect("fixed service is valid"),
        OperationId::parse("GetBucketPolicy").expect("fixed operation is valid"),
        Some(other),
    )
    .expect("parent-scoped operation is valid");
    let detail = [DetailNeed {
        rule_id: "parent-rule",
        resource: &bucket,
        field: f,
        operation: &wrong_parent,
    }];
    let detail_rules = [RuleRequirements {
        rule_id: "parent-rule",
        fields: &[required(f)],
        operations: std::slice::from_ref(&wrong_parent),
        details: &detail,
    }];
    assert!(matches!(
        compile_requests(&Catalog, &detail_rules, &selected, &[], &[]),
        Err(PlanError::IncompatibleDetailScope)
    ));

    let bulk_rules = [RuleRequirements {
        rule_id: "parent-rule",
        fields: &[required(f)],
        operations: std::slice::from_ref(&wrong_parent),
        details: &[],
    }];
    let wrong_parent_bulk = [BulkField {
        resource: &bucket,
        field: f,
        status: BulkFieldStatus::Verified,
        source_scope: &wrong_parent,
    }];
    assert!(matches!(
        compile_requests(&Catalog, &bulk_rules, &selected, &[], &wrong_parent_bulk),
        Err(PlanError::IncompatibleBulkScope)
    ));
}

#[test]
fn maximum_duplicate_bulk_and_detail_inputs_are_grouped_once() {
    let bucket = resource("bucket-a");
    let op = scope("s3", "ListBuckets");
    let detail_op = scope("s3", "GetBucketPolicy");
    let f = field(1);
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let operations = [detail_op, op];
    let [detail_op_ref, op_ref] = &operations;
    let details = vec![
        DetailNeed {
            rule_id: "rule",
            resource: &bucket,
            field: f,
            operation: detail_op_ref,
        };
        MAX_DETAIL_NEEDS
    ];
    let rules = [RuleRequirements {
        rule_id: "rule",
        fields: &[required(f)],
        operations: &operations,
        details: &details,
    }];
    let outcomes = [
        ScopeOutcome::Complete,
        ScopeOutcome::Partial,
        ScopeOutcome::Inaccessible,
        ScopeOutcome::Unsupported,
        ScopeOutcome::Failed,
        ScopeOutcome::Unobserved,
    ];
    let evidence: Vec<ScopeEvidence<'_>> = (0..MAX_SCOPE_EVIDENCE)
        .map(|index| ScopeEvidence {
            scope: op_ref,
            outcome: outcomes[index % outcomes.len()],
        })
        .collect();
    let bulk = vec![
        BulkField {
            resource: &bucket,
            field: f,
            status: BulkFieldStatus::Unknown,
            source_scope: op_ref,
        };
        MAX_BULK_FIELDS
    ];

    let plan = compile_requests(&Catalog, &rules, &selected, &evidence, &bulk).unwrap();
    assert_eq!(
        plan.scopes[1].conflicting_observations.len(),
        outcomes.len()
    );
    assert_eq!(plan.scopes[0].state, ScopeState::Pending);
    assert_eq!(plan.bulk_fields.len(), 1);
    assert_eq!(plan.bulk_fields[0].state, BulkEvidenceState::Unknown);
    assert!(plan.bulk_fields[0].conflicting_source_evidence);
    assert_eq!(plan.bulk_fields[0].source_scope, plan.scopes[1].scope);
    assert_eq!(plan.targeted.len(), 1);
    assert_eq!(plan.targeted[0].source_rules, vec!["rule"]);
    assert_eq!(plan.publication, PublicationState::Unknown);
}

#[test]
fn detail_need_cannot_be_attributed_to_another_rule() {
    let bucket = resource("bucket-a");
    let op = scope("s3", "ListBuckets");
    let f = field(1);
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let details = [DetailNeed {
        rule_id: "other",
        resource: &bucket,
        field: f,
        operation: &op,
    }];
    let rules = [RuleRequirements {
        rule_id: "owner",
        fields: &[required(f)],
        operations: std::slice::from_ref(&op),
        details: &details,
    }];
    assert!(matches!(
        compile_requests(&Catalog, &rules, &selected, &[], &[]),
        Err(PlanError::DetailRuleMismatch)
    ));
}

#[test]
fn default_resources_are_preserved_and_partial_or_missing_scope_never_claims_negative_evidence() {
    let bucket = resource("default-bucket");
    let op = scope("s3", "ListBuckets");
    let f = field(1);
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Default,
    }];
    let rules = [RuleRequirements {
        rule_id: "rule",
        fields: &[required(f)],
        operations: std::slice::from_ref(&op),
        details: &[],
    }];
    let partial = [ScopeEvidence {
        scope: &op,
        outcome: ScopeOutcome::Partial,
    }];
    let plan = compile_requests(&Catalog, &rules, &selected, &partial, &[]).unwrap();
    assert_eq!(plan.resources[0].eligibility, ResourceEligibility::Default);
    assert_eq!(
        plan.scopes[0].state,
        ScopeState::Unknown {
            reason: UnknownReason::Partial,
            source: &op
        }
    );
    assert_eq!(
        plan.scopes[0].evidence.map(|item| item.outcome),
        Some(ScopeOutcome::Partial)
    );
    assert_eq!(plan.publication, PublicationState::Unknown);
    assert!(plan.targeted.is_empty());

    let missing = compile_requests(&Catalog, &rules, &selected, &[], &[]).unwrap();
    assert_eq!(missing.scopes[0].state, ScopeState::Pending);
    assert_eq!(missing.publication, PublicationState::Pending);
}

#[test]
fn conflicting_scope_results_are_unknown_and_conflicting_bulk_fields_are_not_reused() {
    let bucket = resource("bucket-a");
    let op = scope("s3", "ListBuckets");
    let f = field(1);
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let details = [DetailNeed {
        rule_id: "r",
        resource: &bucket,
        field: f,
        operation: &op,
    }];
    let rules = [RuleRequirements {
        rule_id: "r",
        fields: &[required(f)],
        operations: std::slice::from_ref(&op),
        details: &details,
    }];
    let scopes = [
        ScopeEvidence {
            scope: &op,
            outcome: ScopeOutcome::Complete,
        },
        ScopeEvidence {
            scope: &op,
            outcome: ScopeOutcome::Unsupported,
        },
    ];
    let bulk = [BulkField {
        resource: &bucket,
        field: f,
        status: BulkFieldStatus::Verified,
        source_scope: &op,
    }];
    let plan = compile_requests(&Catalog, &rules, &selected, &scopes, &bulk).unwrap();
    assert_eq!(
        plan.scopes[0].state,
        ScopeState::Unknown {
            reason: UnknownReason::ConflictingScopeEvidence,
            source: &op
        }
    );
    assert_eq!(
        plan.scopes[0].evidence.map(|item| item.outcome),
        Some(ScopeOutcome::Complete)
    );
    assert_eq!(
        plan.scopes[0].conflicting_evidence.map(|item| item.outcome),
        Some(ScopeOutcome::Unsupported)
    );
    assert_eq!(plan.bulk_fields[0].state, BulkEvidenceState::Unknown);
    assert!(plan.targeted.is_empty());
}

#[test]
fn rule_and_operation_limits_accept_exact_bounds_and_reject_adjacent_values() {
    let op = scope("s3", "ListBuckets");
    let operations = vec![op.clone(); MAX_OPERATIONS];
    let exact_operation_rules = [RuleRequirements {
        rule_id: "operations",
        fields: &[],
        operations: &operations,
        details: &[],
    }];
    let exact_operation_plan =
        compile_requests(&Catalog, &exact_operation_rules, &[], &[], &[]).unwrap();
    assert_eq!(exact_operation_plan.operations.len(), 1);
    assert_eq!(exact_operation_plan.operations[0], &op);

    let over_operations = vec![op.clone(); MAX_OPERATIONS + 1];
    let over_operation_rules = [RuleRequirements {
        rule_id: "operations",
        fields: &[],
        operations: &over_operations,
        details: &[],
    }];
    assert!(matches!(
        compile_requests(&Catalog, &over_operation_rules, &[], &[], &[]),
        Err(PlanError::Limit {
            kind: "operations",
            limit: MAX_OPERATIONS
        })
    ));

    let exact_rules: Vec<RuleRequirements<'_>> = (0..MAX_RULES)
        .map(|_| RuleRequirements {
            rule_id: "rule",
            fields: &[],
            operations: &[],
            details: &[],
        })
        .collect();
    assert_eq!(
        compile_requests(&Catalog, &exact_rules, &[], &[], &[])
            .unwrap()
            .publication,
        PublicationState::Ready
    );

    let over_rules: Vec<RuleRequirements<'_>> = (0..MAX_RULES + 1)
        .map(|_| RuleRequirements {
            rule_id: "rule",
            fields: &[],
            operations: &[],
            details: &[],
        })
        .collect();
    assert!(matches!(
        compile_requests(&Catalog, &over_rules, &[], &[], &[]),
        Err(PlanError::Limit {
            kind: "rules",
            limit: MAX_RULES
        })
    ));
}

#[test]
fn resource_scope_and_bulk_limits_accept_exact_bound_and_reject_adjacent_values() {
    let bucket = resource("bucket-a");
    let other = resource("bucket-b");
    let op = scope("s3", "ListBuckets");
    let f = field(1);
    let operation_rules = [RuleRequirements {
        rule_id: "r",
        fields: &[required(f)],
        operations: std::slice::from_ref(&op),
        details: &[],
    }];
    let resources: Vec<SelectedResource<'_>> = (0..MAX_RESOURCES)
        .map(|index| SelectedResource {
            key: if index % 2 == 0 { &bucket } else { &other },
            eligibility: ResourceEligibility::Default,
        })
        .collect();
    let exact_resource_plan =
        compile_requests(&Catalog, &operation_rules, &resources, &[], &[]).unwrap();
    assert_eq!(exact_resource_plan.resources.len(), MAX_RESOURCES);
    assert_eq!(
        exact_resource_plan.resources[0].eligibility,
        ResourceEligibility::Default
    );
    let mut over_resources = resources;
    over_resources.push(SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    });
    assert!(matches!(
        compile_requests(&Catalog, &operation_rules, &over_resources, &[], &[]),
        Err(PlanError::Limit {
            kind: "resources",
            limit: MAX_RESOURCES
        })
    ));

    let exact_scopes: Vec<ScopeEvidence<'_>> = (0..MAX_SCOPE_EVIDENCE)
        .map(|_| ScopeEvidence {
            scope: &op,
            outcome: ScopeOutcome::Complete,
        })
        .collect();
    assert_eq!(
        compile_requests(&Catalog, &operation_rules, &[], &exact_scopes, &[])
            .unwrap()
            .scopes
            .len(),
        1
    );
    let mut over_scopes = exact_scopes.clone();
    over_scopes.push(ScopeEvidence {
        scope: &op,
        outcome: ScopeOutcome::Complete,
    });
    assert!(matches!(
        compile_requests(&Catalog, &operation_rules, &[], &over_scopes, &[]),
        Err(PlanError::Limit {
            kind: "scope evidence",
            limit: MAX_SCOPE_EVIDENCE
        })
    ));

    let exact_bulk: Vec<BulkField<'_>> = (0..MAX_BULK_FIELDS)
        .map(|_| BulkField {
            resource: &bucket,
            field: f,
            status: BulkFieldStatus::Verified,
            source_scope: &op,
        })
        .collect();
    assert_eq!(
        compile_requests(
            &Catalog,
            &operation_rules,
            &[SelectedResource {
                key: &bucket,
                eligibility: ResourceEligibility::Eligible
            }],
            &[],
            &exact_bulk
        )
        .unwrap()
        .bulk_fields
        .len(),
        1
    );
    let mut over_bulk = exact_bulk;
    over_bulk.push(BulkField {
        resource: &bucket,
        field: f,
        status: BulkFieldStatus::Verified,
        source_scope: &op,
    });
    assert!(matches!(
        compile_requests(
            &Catalog,
            &operation_rules,
            &[SelectedResource {
                key: &bucket,
                eligibility: ResourceEligibility::Eligible
            }],
            &[],
            &over_bulk
        ),
        Err(PlanError::Limit {
            kind: "bulk fields",
            limit: MAX_BULK_FIELDS
        })
    ));
}

#[test]
fn detail_limit_accepts_the_exact_bound_and_rejects_the_adjacent_value() {
    let bucket = resource("bucket-a");
    let op = scope("s3", "ListBuckets");
    let f = field(1);
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let exact_details: Vec<DetailNeed<'_>> = (0..MAX_DETAIL_NEEDS)
        .map(|_| DetailNeed {
            rule_id: "r",
            resource: &bucket,
            field: f,
            operation: &op,
        })
        .collect();
    let exact_rules = [RuleRequirements {
        rule_id: "r",
        fields: &[required(f)],
        operations: std::slice::from_ref(&op),
        details: &exact_details,
    }];
    let exact_plan = compile_requests(&Catalog, &exact_rules, &selected, &[], &[]).unwrap();
    assert_eq!(exact_plan.targeted.len(), 1);
    assert_eq!(exact_plan.targeted[0].source_rules, vec!["r"]);

    let over_details: Vec<DetailNeed<'_>> = (0..MAX_DETAIL_NEEDS + 1)
        .map(|_| DetailNeed {
            rule_id: "r",
            resource: &bucket,
            field: f,
            operation: &op,
        })
        .collect();
    let over_rules = [RuleRequirements {
        rule_id: "r",
        fields: &[required(f)],
        operations: std::slice::from_ref(&op),
        details: &over_details,
    }];
    assert!(matches!(
        compile_requests(&Catalog, &over_rules, &selected, &[], &[]),
        Err(PlanError::Limit {
            kind: "detail needs",
            limit: MAX_DETAIL_NEEDS
        })
    ));
}

#[test]
fn required_field_limit_accepts_the_exact_bound_and_rejects_the_adjacent_value() {
    let max_fields = u32::try_from(MAX_FIELDS).expect("MAX_FIELDS fits in u32");
    let fields: Vec<_> = (1..=max_fields).map(field).map(required).collect();
    let rules = [RuleRequirements {
        rule_id: "limit",
        fields: &fields,
        operations: &[],
        details: &[],
    }];
    let plan = compile_requests(&Catalog, &rules, &[], &[], &[]).unwrap();
    assert_eq!(plan.fields.len(), MAX_FIELDS);
    assert_eq!(plan.fields.first(), fields.first());
    assert_eq!(plan.fields.last(), fields.last());

    let over_limit: Vec<_> = (1..=max_fields + 1).map(field).map(required).collect();
    let over_limit_rules = [RuleRequirements {
        rule_id: "limit",
        fields: &over_limit,
        operations: &[],
        details: &[],
    }];
    assert!(matches!(
        compile_requests(&Catalog, &over_limit_rules, &[], &[], &[]),
        Err(PlanError::Limit {
            kind: "fields",
            limit: MAX_FIELDS
        })
    ));
}

#[test]
fn partial_bulk_field_requests_detail_but_remains_unpublished() {
    let bucket = resource("bucket-a");
    let op = scope("s3", "ListBuckets");
    let f = field(1);
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let details = [DetailNeed {
        rule_id: "r",
        resource: &bucket,
        field: f,
        operation: &op,
    }];
    let rules = [RuleRequirements {
        rule_id: "r",
        fields: &[required(f)],
        operations: std::slice::from_ref(&op),
        details: &details,
    }];
    let scope_evidence = [ScopeEvidence {
        scope: &op,
        outcome: ScopeOutcome::Complete,
    }];
    let bulk = [BulkField {
        resource: &bucket,
        field: f,
        status: BulkFieldStatus::Partial,
        source_scope: &op,
    }];

    let plan = compile_requests(&Catalog, &rules, &selected, &scope_evidence, &bulk).unwrap();
    assert_eq!(plan.bulk_fields[0].state, BulkEvidenceState::Partial);
    assert_eq!(plan.targeted.len(), 1);
    assert_eq!(plan.publication, PublicationState::Pending);
}

#[test]
fn complete_policy_read_resolves_the_listing_without_repeating_it() {
    let bucket = resource("bucket-a");
    let list = scope("s3", "ListBuckets");
    let policy = scope("s3", "GetBucketPolicy");
    let f = field(1);
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let rules = [RuleRequirements {
        rule_id: "policy",
        fields: &[required(f)],
        operations: std::slice::from_ref(&list),
        details: &[DetailNeed {
            rule_id: "policy",
            resource: &bucket,
            field: f,
            operation: &policy,
        }],
    }];
    let scopes = [
        ScopeEvidence {
            scope: &list,
            outcome: ScopeOutcome::Complete,
        },
        ScopeEvidence {
            scope: &policy,
            outcome: ScopeOutcome::Complete,
        },
    ];
    let rows = [
        BulkField {
            resource: &bucket,
            field: f,
            status: BulkFieldStatus::Partial,
            source_scope: &list,
        },
        BulkField {
            resource: &bucket,
            field: f,
            status: BulkFieldStatus::Verified,
            source_scope: &policy,
        },
    ];
    let pending = compile_requests(&Catalog, &rules, &selected, &scopes[..1], &rows[..1]).unwrap();
    assert_eq!(pending.operations, [&list]);
    assert!(
        pending
            .scopes
            .iter()
            .any(|item| { item.scope == &policy && item.state == ScopeState::Pending })
    );
    assert_eq!(pending.targeted.len(), 1);
    assert_eq!(pending.targeted[0].operation, &policy);
    assert_eq!(pending.publication, PublicationState::Pending);
    let resolved = compile_requests(&Catalog, &rules, &selected, &scopes, &rows).unwrap();
    assert_eq!(resolved.operations, [&list]);
    assert!(
        resolved
            .scopes
            .iter()
            .any(|item| { item.scope == &policy && item.state == ScopeState::Verified })
    );
    assert!(resolved.targeted.is_empty());
    assert_eq!(
        resolved.field_coverage[0].state,
        BulkEvidenceState::Verified
    );
    let partial_source = resolved
        .bulk_fields
        .iter()
        .find(|row| row.source_scope == &list)
        .unwrap();
    assert_eq!(partial_source.state, BulkEvidenceState::Partial);
    assert_eq!(
        partial_source.source_evidence.map(|item| item.outcome),
        Some(ScopeOutcome::Complete)
    );
    assert_eq!(resolved.publication, PublicationState::Ready);
    let unavailable = [
        scopes[0],
        ScopeEvidence {
            scope: &policy,
            outcome: ScopeOutcome::Unsupported,
        },
    ];
    let adverse = compile_requests(&Catalog, &rules, &selected, &unavailable, &rows).unwrap();
    assert_eq!(adverse.operations, [&list]);
    assert!(adverse.scopes.iter().any(|item| {
        item.scope == &policy
            && item.state
                == (ScopeState::Unknown {
                    reason: UnknownReason::Unsupported,
                    source: &policy,
                })
    }));
    assert_eq!(adverse.publication, PublicationState::Unknown);
    assert!(adverse.targeted.is_empty());
}

#[test]
fn rule_id_limit_accepts_exact_bound_and_rejects_empty_or_adjacent_values() {
    let exact_id = "r".repeat(MAX_RULE_ID_BYTES);
    let exact_rules = [RuleRequirements {
        rule_id: &exact_id,
        fields: &[],
        operations: &[],
        details: &[],
    }];
    assert_eq!(
        compile_requests(&Catalog, &exact_rules, &[], &[], &[])
            .unwrap()
            .publication,
        PublicationState::Ready
    );

    let empty_rules = [RuleRequirements {
        rule_id: "",
        fields: &[],
        operations: &[],
        details: &[],
    }];
    assert!(matches!(
        compile_requests(&Catalog, &empty_rules, &[], &[], &[]),
        Err(PlanError::InvalidRuleId)
    ));

    let over_limit_id = "r".repeat(MAX_RULE_ID_BYTES + 1);
    let over_limit_rules = [RuleRequirements {
        rule_id: &over_limit_id,
        fields: &[],
        operations: &[],
        details: &[],
    }];
    assert!(matches!(
        compile_requests(&Catalog, &over_limit_rules, &[], &[], &[]),
        Err(PlanError::InvalidRuleId)
    ));
}

#[test]
fn scope_conflict_provenance_distinguishes_all_observed_outcomes() {
    let bucket = resource("bucket-a");
    let op = scope("s3", "ListBuckets");
    let f = field(1);
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let rules = [RuleRequirements {
        rule_id: "r",
        fields: &[required(f)],
        operations: std::slice::from_ref(&op),
        details: &[],
    }];
    let observations = [
        ScopeEvidence {
            scope: &op,
            outcome: ScopeOutcome::Complete,
        },
        ScopeEvidence {
            scope: &op,
            outcome: ScopeOutcome::Unsupported,
        },
        ScopeEvidence {
            scope: &op,
            outcome: ScopeOutcome::Failed,
        },
    ];
    let reverse = [observations[2], observations[1], observations[0]];
    let plan = compile_requests(&Catalog, &rules, &selected, &observations, &[]).unwrap();
    let reversed_plan = compile_requests(&Catalog, &rules, &selected, &reverse, &[]).unwrap();

    assert_eq!(plan, reversed_plan);
    assert_eq!(
        plan.scopes[0]
            .conflicting_observations
            .iter()
            .map(|observation| observation.outcome)
            .collect::<Vec<_>>(),
        vec![
            ScopeOutcome::Complete,
            ScopeOutcome::Unsupported,
            ScopeOutcome::Failed
        ]
    );
}

#[test]
fn conflicting_bulk_field_results_are_unknown_and_trigger_one_targeted_request() {
    let bucket = resource("bucket-a");
    let op = scope("s3", "ListBuckets");
    let f = field(1);
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let details = [DetailNeed {
        rule_id: "r",
        resource: &bucket,
        field: f,
        operation: &op,
    }];
    let rules = [RuleRequirements {
        rule_id: "r",
        fields: &[required(f)],
        operations: std::slice::from_ref(&op),
        details: &details,
    }];
    let scope_evidence = [ScopeEvidence {
        scope: &op,
        outcome: ScopeOutcome::Complete,
    }];
    let bulk = [
        BulkField {
            resource: &bucket,
            field: f,
            status: BulkFieldStatus::Verified,
            source_scope: &op,
        },
        BulkField {
            resource: &bucket,
            field: f,
            status: BulkFieldStatus::Unknown,
            source_scope: &op,
        },
    ];

    let plan = compile_requests(&Catalog, &rules, &selected, &scope_evidence, &bulk).unwrap();
    assert_eq!(plan.bulk_fields.len(), 1);
    assert_eq!(plan.bulk_fields[0].state, BulkEvidenceState::Unknown);
    assert_eq!(
        plan.bulk_fields[0].conflict_reason,
        Some(BulkConflictReason::ConflictingStatuses)
    );
    assert_eq!(plan.bulk_fields[0].conflicting_evidence.len(), 2);
    assert_eq!(
        plan.bulk_fields[0]
            .conflicting_evidence
            .iter()
            .map(|observation| observation.status)
            .collect::<Vec<_>>(),
        vec![BulkFieldStatus::Verified, BulkFieldStatus::Unknown]
    );
    assert_eq!(plan.targeted.len(), 1);
    assert_eq!(plan.targeted[0].field, f);
    assert_eq!(plan.publication, PublicationState::Unknown);
}

#[test]
fn scope_and_bulk_conflict_provenance_is_order_independent() {
    let bucket = resource("bucket-a");
    let op = scope("s3", "ListBuckets");
    let f = field(1);
    let selected = [SelectedResource {
        key: &bucket,
        eligibility: ResourceEligibility::Eligible,
    }];
    let rules = [RuleRequirements {
        rule_id: "r",
        fields: &[required(f)],
        operations: std::slice::from_ref(&op),
        details: &[],
    }];
    let scope_rows = [
        ScopeEvidence {
            scope: &op,
            outcome: ScopeOutcome::Complete,
        },
        ScopeEvidence {
            scope: &op,
            outcome: ScopeOutcome::Unsupported,
        },
        ScopeEvidence {
            scope: &op,
            outcome: ScopeOutcome::Failed,
        },
    ];
    let bulk_rows = [
        BulkField {
            resource: &bucket,
            field: f,
            status: BulkFieldStatus::Verified,
            source_scope: &op,
        },
        BulkField {
            resource: &bucket,
            field: f,
            status: BulkFieldStatus::Partial,
            source_scope: &op,
        },
        BulkField {
            resource: &bucket,
            field: f,
            status: BulkFieldStatus::Unknown,
            source_scope: &op,
        },
    ];
    let forward = compile_requests(&Catalog, &rules, &selected, &scope_rows, &bulk_rows).unwrap();
    let reverse_scopes = [scope_rows[2], scope_rows[1], scope_rows[0]];
    let reverse_bulk = [bulk_rows[2], bulk_rows[1], bulk_rows[0]];
    let reverse =
        compile_requests(&Catalog, &rules, &selected, &reverse_scopes, &reverse_bulk).unwrap();

    assert_eq!(forward, reverse);
    assert_eq!(
        forward.scopes[0]
            .conflicting_observations
            .iter()
            .map(|observation| observation.outcome)
            .collect::<Vec<_>>(),
        vec![
            ScopeOutcome::Complete,
            ScopeOutcome::Unsupported,
            ScopeOutcome::Failed
        ]
    );
    assert_eq!(forward.bulk_fields[0].conflicting_evidence.len(), 3);
    assert_eq!(
        forward.bulk_fields[0]
            .conflicting_evidence
            .iter()
            .map(|observation| observation.status)
            .collect::<Vec<_>>(),
        vec![
            BulkFieldStatus::Verified,
            BulkFieldStatus::Partial,
            BulkFieldStatus::Unknown
        ]
    );
    assert!(forward.bulk_fields[0].conflicting_source_evidence);
    assert_eq!(forward.bulk_fields[0].source_scope, forward.scopes[0].scope);
    assert_eq!(
        forward.bulk_fields[0].conflict_reason,
        Some(BulkConflictReason::ConflictingStatusesAndScopeEvidence)
    );
}

#[test]
fn unselected_bulk_resource_is_rejected_before_plan_publication() {
    let selected_resource = resource("selected");
    let other = resource("other");
    let op = scope("s3", "ListBuckets");
    let f = field(1);
    let selected = [SelectedResource {
        key: &selected_resource,
        eligibility: ResourceEligibility::Eligible,
    }];
    let bulk = [BulkField {
        resource: &other,
        field: f,
        status: BulkFieldStatus::Verified,
        source_scope: &op,
    }];
    let rules = [RuleRequirements {
        rule_id: "r",
        fields: &[required(f)],
        operations: std::slice::from_ref(&op),
        details: &[],
    }];
    assert!(matches!(
        compile_requests(&Catalog, &rules, &selected, &[], &bulk),
        Err(PlanError::UnselectedBulkResource)
    ));
}

proptest! {
    #[test]
    fn matching_field_ids_remain_independent_across_catalog_kinds(field_id in 1u32..1000, repeats in 1usize..16) {
        let bucket = resource("bucket");
        let api = ResourceKey { kind: Kind::parse("AWS::ApiGateway::RestApi").unwrap(), ..resource("api") };
        let selected = [&bucket, &api].map(|key| SelectedResource { key, eligibility: ResourceEligibility::Eligible });
        let f = field(field_id);
        let mut fields = vec![required(f); repeats];
        fields.push(FieldRequirement::new(api.kind.clone(), f));
        let op = scope("api-gateway", "GetRestApis");
        let rules = [RuleRequirements { rule_id: "r", fields: &fields, operations: std::slice::from_ref(&op), details: &[] }];
        let evidence = [ScopeEvidence { scope: &op, outcome: ScopeOutcome::Complete }];
        let row = BulkField { resource: &api, field: f, status: BulkFieldStatus::Verified, source_scope: &op };
        let plan = compile_requests(&Catalog, &rules, &selected, &evidence, std::slice::from_ref(&row)).unwrap();
        prop_assert_eq!(plan.fields.len(), 2);
        prop_assert_eq!(plan.field_coverage.len(), 2);
        prop_assert!(plan.field_coverage.iter().any(|r| r.resource == &bucket && r.field == f && r.state == BulkEvidenceState::Pending));
        prop_assert!(plan.field_coverage.iter().any(|r| r.resource == &api && r.field == f && r.state == BulkEvidenceState::Verified));
        let wrong = [BulkField { resource: &bucket, ..row }];
        let rejected = compile_requests(&Catalog, &rules, &selected, &evidence, &wrong);
        prop_assert_eq!(rejected.unwrap_err(), PlanError::IncompatibleBulkScope);
    }

    #[test]
    fn repeated_rules_keep_field_union_unique_and_stable(field_id in 1u32..1000, repeats in 1usize..16) {
        let f = field(field_id);
        let op = scope("s3", "ListBuckets");
        let selected: [SelectedResource<'_>; 0] = [];
        let fields = vec![required(f); repeats];
        let operations: Vec<ScopeKey> = (0..repeats).map(|_| op.clone()).collect();
        let rules: Vec<RuleRequirements<'_>> = (0..repeats)
            .map(|_| RuleRequirements { rule_id: "r", fields: &fields, operations: &operations, details: &[] })
            .collect();
        let plan = compile_requests(&Catalog, &rules, &selected, &[], &[]).unwrap();
        prop_assert_eq!(plan.fields, vec![required(f)]);
        prop_assert_eq!(plan.operations.len(), 1);
    }

    #[test]
    fn accepted_evidence_becomes_unknown_on_unsupported_scope(field_id in 1u32..1000, repeats in 1usize..16) {
        let bucket = resource("bucket-a");
        let op = scope("s3", "ListBuckets");
        let f = field(field_id);
        let selected = [SelectedResource { key: &bucket, eligibility: ResourceEligibility::Eligible }];
        let fields = vec![required(f); repeats];
        let operations = vec![op.clone(); repeats];
        let details: Vec<Vec<DetailNeed<'_>>> = (0..repeats)
            .map(|_| vec![DetailNeed { rule_id: "r", resource: &bucket, field: f, operation: &op }])
            .collect();
        let rules: Vec<RuleRequirements<'_>> = details
            .iter()
            .map(|needs| RuleRequirements { rule_id: "r", fields: &fields, operations: &operations, details: needs })
            .collect();
        let accepted = [ScopeEvidence { scope: &op, outcome: ScopeOutcome::Complete }];
        let accepted_plan = compile_requests(&Catalog, &rules, &selected, &accepted, &[]).unwrap();
        prop_assert_eq!(accepted_plan.scopes[0].state, ScopeState::Verified);
        prop_assert_eq!(accepted_plan.targeted.len(), 1);
        prop_assert_eq!(accepted_plan.targeted[0].source_rules.as_slice(), &["r"]);

        let adverse = [ScopeEvidence { scope: &op, outcome: ScopeOutcome::Unsupported }];
        let adverse_plan = compile_requests(&Catalog, &rules, &selected, &adverse, &[]).unwrap();
        prop_assert_eq!(adverse_plan.fields, accepted_plan.fields);
        prop_assert_eq!(adverse_plan.operations, accepted_plan.operations);
        prop_assert_eq!(adverse_plan.scopes[0].state, ScopeState::Unknown { reason: UnknownReason::Unsupported, source: &op });
        prop_assert!(adverse_plan.targeted.is_empty());
        prop_assert_eq!(adverse_plan.publication, PublicationState::Unknown);
    }
}
