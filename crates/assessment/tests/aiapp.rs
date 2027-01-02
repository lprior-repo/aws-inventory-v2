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

use inventory_assessment::ownership::app::{
    AppError, ApplicationEvidenceSource, ApplicationGroup, ApplicationMatch,
    ApplicationMembershipEvidence, ApplicationMembershipInput, ApplicationProvenance,
    ApplicationRejection, ApplicationTarget, ApprovedMapping, CatalogCoverage, CatalogEntry,
    EnvironmentId, EvidenceCoverage, ServiceCatalogId, ServiceCatalogRef, ServiceId, SourceRef,
    StackRelationEvidence, StackRelationship, group_applications,
};
use inventory_assessment::ownership::app::{ApplicationId, MAX_APPLICATIONS_PER_WORKLOAD};
use inventory_assessment::ownership::u01::{ConfiguredStrategy, OwnershipPolicy};
use inventory_core::inventory::{AccountId, Kind, Region, Relation, ResourceId, ResourceKey};

const ACCOUNT: &str = "111122223333";
const OTHER_ACCOUNT: &str = "444455556666";
const SERVICE_NAME: &str = "payments-api";

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn policy() -> Result<OwnershipPolicy, inventory_assessment::ownership::u01::PolicyError> {
    let configured = [
        ("ExplicitOverride", 0),
        ("Directory", 1),
        ("Iac", 2),
        ("Tags", 3),
        ("Stack", 4),
        ("Application", 5),
        ("DedicatedAccount", 6),
        ("OptInNaming", 7),
    ]
    .into_iter()
    .map(|(strategy, priority)| ConfiguredStrategy {
        strategy: strategy.to_owned(),
        priority,
    })
    .collect::<Vec<_>>();
    OwnershipPolicy::parse(&configured, "owner")
}

fn resource(
    account: &str,
    region: &str,
    id: &str,
) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse("aws::ecs::service")?,
        id: ResourceId::parse(id)?,
    })
}

fn source(value: &str) -> Result<SourceRef, AppError> {
    SourceRef::parse(value)
}

fn entry(app: &str, service: &str) -> Result<CatalogEntry, AppError> {
    Ok(CatalogEntry::new(
        ServiceCatalogId::parse("catalog:workload")?,
        ServiceId::parse(service)?,
        ApplicationId::parse(app)?,
        None,
        source(&format!("doc://catalog/{service}"))?,
    ))
}

fn input(
    key: ResourceKey,
    name: &str,
    catalog_entries: Vec<CatalogEntry>,
    mappings: Vec<ApprovedMapping>,
    stack_relations: Vec<StackRelationEvidence>,
) -> Result<ApplicationMembershipInput, AppError> {
    ApplicationMembershipInput::new(
        key,
        name.to_owned(),
        ApplicationMembershipEvidence::new(
            catalog_entries,
            mappings,
            stack_relations,
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        ),
    )
}

fn empty_catalog(entries: Vec<CatalogEntry>) -> Result<ServiceCatalogRef, AppError> {
    ServiceCatalogRef::new(
        ServiceCatalogId::parse("catalog:workload")?,
        entries,
        CatalogCoverage::Complete,
    )
}

fn group_identity(group: &ApplicationGroup) -> (ApplicationId, Option<EnvironmentId>, ServiceId) {
    (
        group.application_id().clone(),
        group.environment_id().cloned(),
        group.service_id().clone(),
    )
}

fn approved_mapping(mapping_id: &str, application_id: &str) -> Result<ApprovedMapping, AppError> {
    ApprovedMapping::new(
        mapping_id.to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse(application_id)?,
            ServiceId::parse("payments")?,
            None,
        ),
        source(&format!("doc://mapping/{mapping_id}"))?,
        true,
    )
}

fn assert_service_conflict_evidence(
    outcome: &inventory_assessment::ownership::app::ApplicationGroupingOutcome,
    resources: &[ResourceKey],
) -> TestResult {
    assert!(outcome.groups().is_empty());
    assert_eq!(outcome.unknown().len(), resources.len());
    for resource in resources {
        assert!(outcome.rejected().iter().any(|rejection| matches!(
            rejection,
            ApplicationRejection::ConflictingServiceMembership { resources: next_resources, candidates, .. }
                if next_resources.iter().any(|rejected| rejected == resource)
                    && candidates.len() == 3
                    && ["mapping:left", "mapping:right", "mapping:right-alt"].iter().all(|id| {
                        candidates.iter().any(|candidate| matches!(
                            candidate.provenance(),
                            ApplicationProvenance::ApprovedTagMapping { mapping_id, .. }
                                if mapping_id == id
                        ))
                    })
        )));
    }
    Ok(())
}

#[test]
fn catalog_and_approved_mapping_group_deployed_members_across_regions() -> TestResult {
    let declaration = entry("app:payments", "payments")?;
    let mapping = ApprovedMapping::new(
        "map:payments".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        source("doc://catalog/payments")?,
        true,
    )?;
    let east = input(
        resource(ACCOUNT, "us-east-1", "payments-api")?,
        SERVICE_NAME,
        vec![declaration.clone()],
        vec![mapping.clone()],
        vec![],
    )?;
    let west_key = resource(OTHER_ACCOUNT, "eu-west-1", "payments-api")?;
    let west = input(
        west_key.clone(),
        SERVICE_NAME,
        vec![declaration.clone()],
        vec![mapping.clone()],
        vec![],
    )?;
    let catalog = empty_catalog(vec![declaration])?;
    let grouped = group_applications(&[west, east], &catalog, &[mapping], &[], &policy()?)?;
    assert!(grouped.evaluated_resources().contains(&west_key));
    let group = grouped
        .groups()
        .iter()
        .find(|group| group.application_id().as_str() == "app:payments")
        .ok_or("missing payments application")?;
    assert_eq!(group.service_id().as_str(), "payments");
    assert_eq!(group.members().len(), 2);
    let resolved_east = resource(ACCOUNT, "us-east-1", "payments-api")?;
    assert!(matches!(
        grouped.classify_members(&resolved_east, &west_key),
        ApplicationMatch::ProvenanceBackedGroup(found) if found.application_id().as_str() == "app:payments"
    ));
    assert_eq!(
        group.members().first().map(|member| member.region()),
        Some("us-east-1")
    );
    assert_eq!(
        group.members().get(1).map(|member| member.region()),
        Some("eu-west-1")
    );
    assert!(group.provenance().iter().any(|provenance| matches!(
        provenance,
        ApplicationProvenance::ApprovedTagMapping { mapping_id, source_ref }
            if mapping_id == "map:payments" && source_ref.as_str() == "doc://catalog/payments"
    )));
    Ok(())
}

#[test]
fn independently_declared_applications_are_unrelated_to_the_consumer() -> TestResult {
    let payments = entry("app:payments", "payments")?;
    let orders = entry("app:orders", "orders")?;
    let left = resource(ACCOUNT, "us-east-1", "payments-api")?;
    let right = resource(OTHER_ACCOUNT, "eu-west-1", "orders-api")?;
    let inputs = [
        input(
            left.clone(),
            "payments-api",
            vec![payments.clone()],
            vec![],
            vec![],
        )?,
        input(
            right.clone(),
            "orders-api",
            vec![orders.clone()],
            vec![],
            vec![],
        )?,
    ];
    let result = group_applications(
        &inputs,
        &empty_catalog(vec![payments, orders])?,
        &[],
        &[],
        &policy()?,
    )?;
    assert_eq!(result.groups().len(), 2);
    assert!(matches!(
        result.classify_members(&left, &right),
        ApplicationMatch::Unrelated
    ));
    Ok(())
}

#[test]
fn similar_name_only_never_merges_after_an_independent_valid_call() -> TestResult {
    let declaration = entry("app:payments", "payments")?;
    let mapping = ApprovedMapping::new(
        "map:payments".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        source("doc://catalog/payments")?,
        true,
    )?;
    let valid = input(
        resource(ACCOUNT, "us-east-1", "payments-api")?,
        SERVICE_NAME,
        vec![declaration.clone()],
        vec![mapping.clone()],
        vec![],
    )?;
    let catalog = empty_catalog(vec![declaration])?;
    let accepted = group_applications(&[valid], &catalog, &[mapping], &[], &policy()?)?;
    assert_eq!(accepted.groups().len(), 1);

    let unrelated = resource(OTHER_ACCOUNT, "eu-west-1", "payments-api")?;
    assert!(matches!(
        accepted.classify_members(&resource(ACCOUNT, "us-east-1", "payments-api")?, &unrelated),
        ApplicationMatch::Unresolved {
            left: false,
            right: true
        }
    ));
    let names_only = [
        input(
            resource(ACCOUNT, "us-east-1", "orders-1")?,
            "orders-api",
            vec![],
            vec![],
            vec![],
        )?,
        input(
            resource(OTHER_ACCOUNT, "eu-west-1", "orders-2")?,
            "orders_api",
            vec![],
            vec![],
            vec![],
        )?,
    ];
    let rejected = group_applications(&names_only, &catalog, &[], &[], &policy()?)?;
    assert!(rejected.groups().is_empty());
    assert_eq!(rejected.unknown().len(), 2);
    let left = resource(ACCOUNT, "us-east-1", "orders-1")?;
    let right = resource(OTHER_ACCOUNT, "eu-west-1", "orders-2")?;
    assert!(matches!(
        rejected.classify_members(&left, &right),
        ApplicationMatch::SimilarNameOnly
    ));
    assert!(rejected.rejected().iter().any(|item| matches!(
        item,
        ApplicationRejection::SimilarNameOnly { names, regions, .. }
            if names == &["orders-api", "orders_api"] && regions == &["us-east-1", "eu-west-1"]
    )));
    Ok(())
}

#[test]
fn incomplete_higher_rank_mapping_evidence_recovers_without_stale_unknown_state() -> TestResult {
    let declaration = entry("app:payments", "payments")?;
    let key = resource(ACCOUNT, "us-east-1", "payments-api")?;
    let complete = input(
        key.clone(),
        SERVICE_NAME,
        vec![declaration.clone()],
        vec![],
        vec![],
    )?;
    let partial = ApplicationMembershipInput::new(
        key.clone(),
        SERVICE_NAME.to_owned(),
        ApplicationMembershipEvidence::new(
            vec![declaration.clone()],
            vec![],
            vec![],
            EvidenceCoverage::Failed,
            EvidenceCoverage::Complete,
        ),
    )?;
    let catalog = empty_catalog(vec![declaration])?;
    let policy = policy()?;

    let valid = group_applications(&[complete.clone()], &catalog, &[], &[], &policy)?;
    let expected_group = valid
        .groups()
        .first()
        .ok_or("valid catalog evidence did not group")?;
    let valid_identity = group_identity(expected_group);
    assert!(matches!(
        valid.classify_members(&key, &key),
        ApplicationMatch::ProvenanceBackedGroup(group)
            if group.application_id() == &valid_identity.0
                && group.environment_id() == valid_identity.1.as_ref()
                && group.service_id() == &valid_identity.2
    ));

    let adverse = group_applications(&[partial], &catalog, &[], &[], &policy)?;
    assert!(adverse.groups().is_empty());
    assert_eq!(adverse.unknown(), &[key.clone()]);
    assert!(adverse.evidence_gaps().iter().any(|gap| {
        gap.resource() == &key
            && gap.source() == ApplicationEvidenceSource::ApprovedTagMapping
            && gap.coverage() == EvidenceCoverage::Failed
    }));
    assert!(matches!(
        adverse.classify_members(&key, &key),
        ApplicationMatch::Unresolved {
            left: true,
            right: true
        }
    ));

    let recovered = group_applications(&[complete], &catalog, &[], &[], &policy)?;
    let recovered_group = recovered
        .groups()
        .first()
        .ok_or("complete evidence did not recover grouping")?;
    assert_eq!(group_identity(recovered_group), valid_identity);
    assert!(matches!(
        recovered.classify_members(&key, &key),
        ApplicationMatch::ProvenanceBackedGroup(_)
    ));
    Ok(())
}

#[test]
fn incomplete_lower_ranked_evidence_does_not_block_approved_mapping() -> TestResult {
    let declaration = entry("app:payments", "payments")?;
    let mapping = approved_mapping("mapping:preferred", "app:orders")?;
    let key = resource(ACCOUNT, "us-east-1", "payments-api")?;
    let member = ApplicationMembershipInput::new(
        key.clone(),
        SERVICE_NAME.to_owned(),
        ApplicationMembershipEvidence::new(
            vec![declaration],
            vec![mapping.clone()],
            vec![],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Partial,
        ),
    )?;
    let partial_catalog = ServiceCatalogRef::new(
        ServiceCatalogId::parse("catalog:workload")?,
        vec![],
        CatalogCoverage::Partial,
    )?;
    let result = group_applications(&[member], &partial_catalog, &[mapping], &[], &policy()?)?;
    let group = result
        .groups()
        .first()
        .ok_or("approved mapping was suppressed by lower-ranked incomplete evidence")?;
    assert_eq!(group.application_id().as_str(), "app:orders");
    assert!(group.provenance().iter().any(|provenance| matches!(
        provenance,
        ApplicationProvenance::ApprovedTagMapping { mapping_id, .. }
            if mapping_id == "mapping:preferred"
    )));
    assert!(result.evidence_gaps().iter().any(|gap| {
        gap.resource() == &key
            && gap.source() == ApplicationEvidenceSource::ServiceCatalog
            && gap.coverage() == EvidenceCoverage::Partial
    }));
    assert!(result.evidence_gaps().iter().any(|gap| {
        gap.resource() == &key
            && gap.source() == ApplicationEvidenceSource::StackRelationship
            && gap.coverage() == EvidenceCoverage::Partial
    }));
    Ok(())
}
#[test]
fn higher_precedence_mapping_wins_but_catalog_disagreement_remains_visible() -> TestResult {
    let declaration = entry("app:payments", "payments")?;
    let mapping = ApprovedMapping::new(
        "mapping:higher".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:orders")?,
            ServiceId::parse("payments")?,
            None,
        ),
        source("doc://mapping/orders")?,
        true,
    )?;
    let member = input(
        resource(ACCOUNT, "us-east-1", "payments-api")?,
        SERVICE_NAME,
        vec![declaration.clone()],
        vec![mapping.clone()],
        vec![],
    )?;
    let result = group_applications(
        &[member],
        &empty_catalog(vec![declaration])?,
        &[mapping],
        &[],
        &policy()?,
    )?;
    let selected = result.groups().first().ok_or("mapping did not win")?;
    assert_eq!(selected.application_id().as_str(), "app:orders");
    assert!(result.rejected().iter().any(|rejection| matches!(
        rejection,
        ApplicationRejection::ConflictingMembershipCandidates { candidates, .. }
            if candidates.iter().any(|candidate| matches!(
                candidate.provenance(),
                ApplicationProvenance::DeclaredServiceCatalog { .. }
            ))
    )));
    assert!(selected.provenance().iter().any(|provenance| matches!(
        provenance,
        ApplicationProvenance::ApprovedTagMapping { mapping_id, .. } if mapping_id == "mapping:higher"
    )));
    Ok(())
}

#[test]
fn conflicting_catalog_declarations_do_not_select_or_exceed_workload_bound() -> TestResult {
    let payment = entry("app:payments", "payments")?;
    let order = entry("app:orders", "payments")?;
    let mapping = ApprovedMapping::new(
        "mapping:third".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:inventory")?,
            ServiceId::parse("payments")?,
            None,
        ),
        source("doc://mapping/inventory")?,
        true,
    )?;
    let member = input(
        resource(ACCOUNT, "us-east-1", "payments-api")?,
        SERVICE_NAME,
        vec![payment.clone(), order.clone()],
        vec![mapping.clone()],
        vec![],
    )?;
    let catalog = empty_catalog(vec![payment.clone(), order.clone()])?;
    let preferred_mapping = ApprovedMapping::new(
        "mapping:preferred".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        source("doc://mapping/preferred")?,
        true,
    )?;
    let preferred_member = input(
        resource(ACCOUNT, "us-east-1", "preferred-api")?,
        SERVICE_NAME,
        vec![payment.clone(), order.clone()],
        vec![preferred_mapping.clone()],
        vec![],
    )?;
    let preferred = group_applications(
        &[preferred_member],
        &catalog,
        &[preferred_mapping],
        &[],
        &policy()?,
    )?;
    assert_eq!(
        preferred
            .groups()
            .first()
            .map(|group| group.application_id().as_str()),
        Some("app:payments")
    );
    assert!(preferred.rejected().iter().any(|rejection| matches!(
        rejection,
        ApplicationRejection::ConflictingCatalogDeclaration { .. }
    )));
    assert!(matches!(
        group_applications(
            &[member.clone()],
            &catalog,
            &[mapping.clone()],
            &[],
            &policy()?
        ),
        Err(AppError::TooManyApplications {
            observed: 3,
            max: 2
        })
    ));
    let unresolved = group_applications(&[member], &catalog, &[], &[], &policy()?)?;
    assert!(unresolved.groups().is_empty());
    assert!(unresolved.rejected().iter().any(|rejection| matches!(
        rejection,
        ApplicationRejection::ConflictingCatalogDeclaration { candidates, .. }
            if candidates.len() == 2
    )));
    assert_eq!(unresolved.unknown().len(), 1);
    Ok(())
}

#[test]
fn same_rank_approved_mapping_conflict_stays_unresolved() -> TestResult {
    let left = ApprovedMapping::new(
        "mapping:left".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:left")?,
            ServiceId::parse("payments")?,
            None,
        ),
        source("doc://left")?,
        true,
    )?;
    let right = ApprovedMapping::new(
        "mapping:right".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:right")?,
            ServiceId::parse("payments")?,
            None,
        ),
        source("doc://right")?,
        true,
    )?;
    let membership = input(
        resource(ACCOUNT, "us-east-1", "payments-api")?,
        SERVICE_NAME,
        vec![],
        vec![left.clone(), right.clone()],
        vec![],
    )?;
    let unapproved = ApprovedMapping::new(
        "mapping:unapproved".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        source("doc://unapproved")?,
        true,
    )?;
    let unapproved_member = input(
        resource(ACCOUNT, "us-east-1", "unapproved-api")?,
        SERVICE_NAME,
        vec![],
        vec![unapproved],
        vec![],
    )?;
    let unapproved_result = group_applications(
        &[unapproved_member],
        &empty_catalog(vec![])?,
        &[],
        &[],
        &policy()?,
    )?;
    assert!(unapproved_result.groups().is_empty());
    assert!(
        unapproved_result
            .rejected()
            .iter()
            .any(|rejection| matches!(
                rejection,
                ApplicationRejection::UnverifiedMapping { mapping_id, .. }
                    if mapping_id == "mapping:unapproved"
            ))
    );
    let unapproved_key = resource(ACCOUNT, "us-east-1", "unapproved-api")?;
    let outside_key = resource(OTHER_ACCOUNT, "eu-west-1", "outside-api")?;
    assert!(matches!(
        unapproved_result.classify_members(&unapproved_key, &outside_key),
        ApplicationMatch::Unresolved {
            left: true,
            right: true
        }
    ));
    let catalog = empty_catalog(vec![])?;
    let forward = group_applications(
        &[membership.clone()],
        &catalog,
        &[left.clone(), right.clone()],
        &[],
        &policy()?,
    )?;
    let result = group_applications(&[membership], &catalog, &[right, left], &[], &policy()?)?;
    assert_eq!(result, forward);
    assert!(result.groups().is_empty());
    assert_eq!(result.unknown().len(), 1);
    let resolved_left = resource(ACCOUNT, "us-east-1", "payments-api")?;
    let resolved_right = resource(ACCOUNT, "us-east-1", "payments-api-copy")?;
    assert!(matches!(
        result.classify_members(&resolved_left, &resolved_right),
        ApplicationMatch::Unresolved {
            left: true,
            right: true
        }
    ));
    let similarly_named = resource(OTHER_ACCOUNT, "eu-west-1", "payments-api-copy")?;
    assert!(matches!(
        result.classify_members(&resolved_left, &similarly_named),
        ApplicationMatch::Unresolved {
            left: true,
            right: true
        }
    ));
    assert!(result.rejected().iter().any(|item| matches!(
        item,
        ApplicationRejection::ConflictingMembershipCandidates { candidates, .. }
            if candidates.len() == 2
    )));
    Ok(())
}

#[test]
fn service_conflicts_retain_every_mapping_candidate_independent_of_input_order() -> TestResult {
    let mappings = [
        approved_mapping("mapping:left", "app:left")?,
        approved_mapping("mapping:right", "app:right")?,
        approved_mapping("mapping:right-alt", "app:right")?,
    ];
    let resources = [
        resource(ACCOUNT, "us-east-1", "payments-left")?,
        resource(OTHER_ACCOUNT, "eu-west-1", "payments-right")?,
        resource(ACCOUNT, "eu-west-1", "payments-right-copy")?,
    ];
    let [left_resource, right_resource, alternate_resource] = &resources;
    let [left_mapping, right_mapping, alternate_mapping] = &mappings;
    let inputs = [
        input(
            left_resource.clone(),
            SERVICE_NAME,
            vec![],
            vec![left_mapping.clone()],
            vec![],
        )?,
        input(
            right_resource.clone(),
            SERVICE_NAME,
            vec![],
            vec![right_mapping.clone()],
            vec![],
        )?,
        input(
            alternate_resource.clone(),
            SERVICE_NAME,
            vec![],
            vec![alternate_mapping.clone()],
            vec![],
        )?,
    ];
    let [left_input, right_input, alternate_input] = &inputs;
    let forward = group_applications(&inputs, &empty_catalog(vec![])?, &mappings, &[], &policy()?)?;
    let reverse = group_applications(
        &[
            alternate_input.clone(),
            right_input.clone(),
            left_input.clone(),
        ],
        &empty_catalog(vec![])?,
        &mappings,
        &[],
        &policy()?,
    )?;
    assert_eq!(forward, reverse);
    assert_service_conflict_evidence(&forward, &resources)
}

#[test]
fn incomplete_mapping_and_stack_reads_never_become_negative_membership() -> TestResult {
    let declaration = entry("app:payments", "payments")?;
    let catalog = empty_catalog(vec![declaration.clone()])?;
    let mapping_key = resource(ACCOUNT, "us-east-1", "mapping-partial")?;
    let mapping_input = ApplicationMembershipInput::new(
        mapping_key.clone(),
        "payments-api".to_owned(),
        ApplicationMembershipEvidence::new(
            vec![declaration.clone()],
            vec![],
            vec![],
            EvidenceCoverage::Failed,
            EvidenceCoverage::Complete,
        ),
    )?;
    let mapping_result = group_applications(&[mapping_input], &catalog, &[], &[], &policy()?)?;
    let outside = resource(OTHER_ACCOUNT, "eu-west-1", "outside")?;
    assert!(matches!(
        mapping_result.classify_members(&mapping_key, &outside),
        ApplicationMatch::Unresolved {
            left: true,
            right: true
        }
    ));
    assert!(mapping_result.groups().is_empty());
    assert_eq!(mapping_result.unknown(), &[mapping_key.clone()]);
    assert!(mapping_result.evidence_gaps().iter().any(|gap| {
        gap.source() == ApplicationEvidenceSource::ApprovedTagMapping
            && gap.coverage() == EvidenceCoverage::Failed
    }));

    let stack_key = resource(ACCOUNT, "us-east-1", "stack-partial")?;
    let stack_input = ApplicationMembershipInput::new(
        stack_key.clone(),
        "payments-api".to_owned(),
        ApplicationMembershipEvidence::new(
            vec![declaration],
            vec![],
            vec![],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Partial,
        ),
    )?;
    let stack_result = group_applications(&[stack_input], &catalog, &[], &[], &policy()?)?;
    assert!(matches!(
        stack_result.classify_members(&stack_key, &outside),
        ApplicationMatch::Unresolved {
            left: true,
            right: true
        }
    ));
    assert!(stack_result.groups().is_empty());
    assert_eq!(stack_result.unknown(), &[stack_key.clone()]);
    assert!(stack_result.evidence_gaps().iter().any(|gap| {
        gap.source() == ApplicationEvidenceSource::StackRelationship
            && gap.coverage() == EvidenceCoverage::Partial
    }));
    Ok(())
}

#[test]
fn unknown_catalog_entry_does_not_claim_unverified_declaration() -> TestResult {
    let declared = entry("app:payments", "payments")?;
    let external = entry("app:orders", "orders")?;
    let catalog = empty_catalog(vec![declared])?;
    let member = input(
        resource(ACCOUNT, "us-east-1", "orders-api")?,
        "orders-api",
        vec![external],
        vec![],
        vec![],
    )?;
    let result = group_applications(&[member], &catalog, &[], &[], &policy()?)?;
    assert!(result.groups().is_empty());
    assert_eq!(result.unknown().len(), 1);
    assert!(result.rejected().iter().any(|rejection| matches!(
        rejection,
        ApplicationRejection::UndeclaredCatalogEntry { .. }
    )));
    Ok(())
}
#[test]
fn conflicting_mapping_for_service_in_two_regions_is_unresolved() -> TestResult {
    let left_mapping = ApprovedMapping::new(
        "mapping:left".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:left")?,
            ServiceId::parse("payments")?,
            None,
        ),
        source("doc://mapping/left")?,
        true,
    )?;
    let right_mapping = ApprovedMapping::new(
        "mapping:right".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:right")?,
            ServiceId::parse("payments")?,
            None,
        ),
        source("doc://mapping/right")?,
        true,
    )?;
    let left = resource(ACCOUNT, "us-east-1", "payments-api")?;
    let right = resource(OTHER_ACCOUNT, "eu-west-1", "payments-api")?;
    let inputs = [
        input(
            left.clone(),
            SERVICE_NAME,
            vec![],
            vec![left_mapping.clone()],
            vec![],
        )?,
        input(
            right.clone(),
            SERVICE_NAME,
            vec![],
            vec![right_mapping.clone()],
            vec![],
        )?,
    ];
    let result = group_applications(
        &inputs,
        &empty_catalog(vec![])?,
        &[left_mapping, right_mapping],
        &[],
        &policy()?,
    )?;
    assert!(result.groups().is_empty());
    assert_eq!(result.unknown().len(), 2);
    assert!(matches!(
        result.classify_members(&left, &right),
        ApplicationMatch::Unresolved {
            left: true,
            right: true
        }
    ));
    Ok(())
}

#[test]
fn non_complete_catalog_coverage_is_preserved_as_unknown() -> TestResult {
    let catalog = ServiceCatalogRef::new(
        ServiceCatalogId::parse("catalog:workload")?,
        vec![],
        CatalogCoverage::Failed,
    )?;
    let missing_key = resource(ACCOUNT, "us-east-1", "payments-api")?;
    let member = input(missing_key.clone(), SERVICE_NAME, vec![], vec![], vec![])?;
    let result = group_applications(&[member], &catalog, &[], &[], &policy()?)?;
    assert_eq!(result.catalog_coverage(), &CatalogCoverage::Failed);
    assert!(result.groups().is_empty());
    assert_eq!(result.unknown().len(), 1);
    let other = resource(OTHER_ACCOUNT, "eu-west-1", "outside-api")?;
    assert!(matches!(
        result.classify_members(&missing_key, &other),
        ApplicationMatch::Unresolved {
            left: true,
            right: true
        }
    ));
    assert!(result.evidence_gaps().iter().any(|gap| {
        gap.source() == ApplicationEvidenceSource::ServiceCatalog
            && gap.coverage() == EvidenceCoverage::Failed
    }));
    Ok(())
}

#[test]
fn one_workload_rejects_third_application_without_publishing_groups() -> TestResult {
    let mut declarations = Vec::new();
    let mut mappings = Vec::new();
    let mut members = Vec::new();
    for (account, app, service) in [
        (ACCOUNT, "app:payments", "payments"),
        (ACCOUNT, "app:orders", "orders"),
        (OTHER_ACCOUNT, "app:inventory", "inventory"),
    ] {
        let declaration = entry(app, service)?;
        let mapping = ApprovedMapping::new(
            format!("mapping:{service}"),
            ApplicationTarget::new(ApplicationId::parse(app)?, ServiceId::parse(service)?, None),
            source(&format!("doc://catalog/{service}"))?,
            true,
        )?;
        declarations.push(declaration.clone());
        mappings.push(mapping.clone());
        members.push(input(
            resource(account, "us-east-1", &format!("{service}-api"))?,
            &format!("{service}-api"),
            vec![declaration],
            vec![mapping],
            vec![],
        )?);
    }
    let catalog = empty_catalog(declarations)?;
    assert_eq!(MAX_APPLICATIONS_PER_WORKLOAD, 2);
    assert!(matches!(
        group_applications(&members, &catalog, &mappings, &[], &policy()?),
        Err(AppError::TooManyApplications {
            observed: 3,
            max: 2
        })
    ));
    let two = group_applications(&members[..2], &catalog, &mappings[..2], &[], &policy()?)?;
    assert_eq!(two.groups().len(), 2);
    assert!(
        two.groups()
            .first()
            .is_some_and(|group| group.application_id().as_str() == "app:orders")
    );
    assert!(
        two.groups()
            .get(1)
            .is_some_and(|group| group.application_id().as_str() == "app:payments")
    );
    Ok(())
}

#[test]
fn valid_typed_stack_relationship_supports_membership() -> TestResult {
    let member_key = resource(ACCOUNT, "us-east-1", "payments-api")?;
    let empty_stack = StackRelationship::new(
        "stack:empty".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        vec![],
        source("doc://stacks/empty")?,
    );
    assert!(matches!(empty_stack, Err(AppError::InvalidStackReference)));
    let stack = StackRelationship::new(
        "stack:payments".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            Some(EnvironmentId::parse("prod")?),
        ),
        vec![member_key.clone()],
        source("doc://stacks/payments")?,
    )?;
    let wrong_relation = StackRelationEvidence::new(
        "stack:payments".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            Some(EnvironmentId::parse("prod")?),
        ),
        Relation::parse("references")?,
        source("doc://stacks/payments")?,
    )?;
    let wrong_member = input(
        member_key.clone(),
        SERVICE_NAME,
        vec![],
        vec![],
        vec![wrong_relation],
    )?;
    let wrong_result = group_applications(
        &[wrong_member],
        &empty_catalog(vec![])?,
        &[],
        &[stack.clone()],
        &policy()?,
    )?;
    assert!(wrong_result.groups().is_empty());
    assert!(wrong_result.rejected().iter().any(|rejection| matches!(
        rejection,
        ApplicationRejection::UnverifiedStackRelation { stack_id, .. }
            if stack_id == "stack:payments"
    )));
    let relation = StackRelationEvidence::new(
        "stack:payments".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            Some(EnvironmentId::parse("prod")?),
        ),
        Relation::parse("ApplicationMember")?,
        source("doc://stacks/payments")?,
    )?;
    let member = input(member_key, SERVICE_NAME, vec![], vec![], vec![relation])?;
    let result = group_applications(
        &[member],
        &empty_catalog(vec![])?,
        &[],
        &[stack],
        &policy()?,
    )?;
    let group = result
        .groups()
        .first()
        .ok_or("typed stack relation not consumed")?;
    assert_eq!(
        group.environment_id().map(EnvironmentId::as_str),
        Some("prod")
    );
    assert!(matches!(
        group.members().first().map(|item_member| item_member.provenance()),
        Some(ApplicationProvenance::StackRelation { stack_id, .. }) if stack_id == "stack:payments"
    ));
    Ok(())
}
