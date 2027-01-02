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

use inventory_assessment::maps::application::ApplicationView;
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::ownership::app::{
    ApplicationId, ApplicationMembershipEvidence, ApplicationMembershipInput,
    ApplicationProvenance, ApplicationTarget, ApprovedMapping, CatalogCoverage, CatalogEntry,
    EvidenceCoverage, ServiceCatalogId, ServiceCatalogRef, ServiceId, SourceRef,
    StackRelationEvidence, StackRelationship, group_applications,
};
use inventory_assessment::ownership::u01::{ConfiguredStrategy, OwnershipPolicy};
use inventory_assessment::ownership::u04::{RepositoryOwnership, resolve_repository_ownership};
use inventory_core::inventory::{AccountId, Kind, Region, Relation, ResourceId, ResourceKey};
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngSeed};
use std::error::Error;

macro_rules! ensure {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err(std::io::Error::other("test condition failed").into());
        }
    };
    ($condition:expr, $($message:tt)+) => {
        if !$condition {
            return Err(std::io::Error::other(format!($($message)+)).into());
        }
    };
}

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(,)?) => {
        match (&$left, &$right) {
            (left, right) if left != right => {
                return Err(std::io::Error::other(format!(
                    "test equality failed: left={left:?}, right={right:?}"
                ))
                .into());
            }
            _ => {}
        }
    };
}

fn resource(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("111122223333")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ecs::service")?,
        id: ResourceId::parse(id)?,
    })
}

fn policy() -> Result<OwnershipPolicy, Box<dyn Error>> {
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
    Ok(OwnershipPolicy::parse(&configured, "owner")?)
}

#[test]
fn verified_mapping_beats_tag_and_author_alone_is_not_enough() -> Result<(), Box<dyn Error>> {
    let resource = resource("u04-repository")?;
    let policy = policy()?;
    let mapping = ApprovedMapping::new(
        "mapping:reviewed".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        SourceRef::parse("doc://mapping/reviewed")?,
        true,
    )?;
    let input = ApplicationMembershipInput::new(
        resource.clone(),
        "payments-api".to_owned(),
        ApplicationMembershipEvidence::new(
            vec![],
            vec![mapping.clone()],
            vec![],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        ),
    )?;
    let catalog = ServiceCatalogRef::new(
        ServiceCatalogId::parse("catalog:workload")?,
        vec![],
        CatalogCoverage::Complete,
    )?;
    let accepted = group_applications(
        &[input],
        &catalog,
        std::slice::from_ref(&mapping),
        &[],
        &policy,
    )?;
    let result = resolve_repository_ownership(&accepted, &resource, Some("app:tag"), Some("alice"));
    ensure!(matches!(
        result,
        RepositoryOwnership::Assigned {
            application_id: "app:payments",
            lower_tag: Some("app:tag"),
            ..
        }
    ));
    ensure_eq!(
        result,
        resolve_repository_ownership(&accepted, &resource, Some("app:tag"), Some("alice")),
    );

    let rejected_mapping = ApprovedMapping::new(
        "mapping:unverified".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        SourceRef::parse("doc://mapping/unverified")?,
        false,
    )?;
    let adverse_input = ApplicationMembershipInput::new(
        resource.clone(),
        "payments-api".to_owned(),
        ApplicationMembershipEvidence::new(
            vec![],
            vec![rejected_mapping],
            vec![],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        ),
    )?;
    let adverse = group_applications(&[adverse_input], &catalog, &[], &[], &policy)?;
    ensure_eq!(
        resolve_repository_ownership(&adverse, &resource, Some("app:tag"), Some("alice")),
        RepositoryOwnership::Unknown {
            tag: Some("app:tag"),
            author: Some("alice"),
        },
    );
    let missing = group_applications(&[], &catalog, &[], &[], &policy)?;
    ensure_eq!(
        resolve_repository_ownership(&missing, &resource, Some("app:tag"), Some("alice")),
        RepositoryOwnership::Unknown {
            tag: Some("app:tag"),
            author: Some("alice"),
        }
    );
    let catalog_entry = CatalogEntry::new(
        ServiceCatalogId::parse("catalog:workload")?,
        ServiceId::parse("payments")?,
        ApplicationId::parse("app:payments")?,
        None,
        SourceRef::parse("doc://catalog/payments")?,
    );
    let catalog_only = ApplicationMembershipInput::new(
        resource.clone(),
        "payments-api".to_owned(),
        ApplicationMembershipEvidence::new(
            vec![catalog_entry.clone()],
            vec![],
            vec![],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        ),
    )?;
    let catalog_only_group = group_applications(
        &[catalog_only],
        &ServiceCatalogRef::new(
            ServiceCatalogId::parse("catalog:workload")?,
            vec![catalog_entry],
            CatalogCoverage::Complete,
        )?,
        &[],
        &[],
        &policy,
    )?;
    ensure_eq!(
        resolve_repository_ownership(
            &catalog_only_group,
            &resource,
            Some("app:tag"),
            Some("alice")
        ),
        RepositoryOwnership::Unknown {
            tag: Some("app:tag"),
            author: Some("alice"),
        }
    );
    Ok(())
}

#[test]
fn application_view_ownership_repeats_mapping_then_rejects_author_only()
-> Result<(), Box<dyn Error>> {
    let resource = resource("u04-view-repository")?;
    let nodes = [resource.clone()];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    })?;
    let mapping = ApprovedMapping::new(
        "mapping:view-reviewed".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        SourceRef::parse("doc://mapping/view-reviewed")?,
        true,
    )?;
    let input = ApplicationMembershipInput::new(
        resource.clone(),
        "payments-api".to_owned(),
        ApplicationMembershipEvidence::new(
            vec![],
            vec![mapping.clone()],
            vec![],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        ),
    )?;
    let catalog = ServiceCatalogRef::new(
        ServiceCatalogId::parse("catalog:workload")?,
        vec![],
        CatalogCoverage::Complete,
    )?;
    let accepted = ApplicationView::from_inputs(
        &graph,
        &[input],
        SnapshotCoverage::Complete,
        &catalog,
        &[mapping],
        &[],
        &policy()?,
    )?;
    let assigned = accepted.repository_ownership_for(&resource, Some("app:tag"), Some("alice"));
    ensure!(matches!(
        assigned,
        Some(RepositoryOwnership::Assigned {
            application_id: "app:payments",
            provenance: ApplicationProvenance::ApprovedTagMapping { mapping_id, source_ref },
            lower_tag: Some("app:tag"),
        }) if mapping_id == "mapping:view-reviewed"
            && source_ref.as_str() == "doc://mapping/view-reviewed"
    ));
    ensure_eq!(
        assigned,
        accepted.repository_ownership_for(&resource, Some("app:tag"), Some("alice")),
    );

    let unverified_mapping = ApprovedMapping::new(
        "mapping:view-unverified".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        SourceRef::parse("doc://mapping/view-unverified")?,
        false,
    )?;
    let adverse_input = ApplicationMembershipInput::new(
        resource.clone(),
        "payments-api".to_owned(),
        ApplicationMembershipEvidence::new(
            vec![],
            vec![unverified_mapping],
            vec![],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        ),
    )?;
    let adverse = ApplicationView::from_inputs(
        &graph,
        &[adverse_input],
        SnapshotCoverage::Partial,
        &catalog,
        &[],
        &[],
        &policy()?,
    )?;
    ensure_eq!(
        adverse.repository_ownership_for(&resource, None, Some("alice")),
        Some(RepositoryOwnership::Unknown {
            tag: None,
            author: Some("alice"),
        }),
    );
    ensure_eq!(
        adverse.repository_ownership_for(&resource, None, None),
        Some(RepositoryOwnership::Unknown {
            tag: None,
            author: None,
        }),
    );
    Ok(())
}

#[test]
fn group_member_ownership_uses_member_specific_evidence() -> Result<(), Box<dyn Error>> {
    let catalog_entry = CatalogEntry::new(
        ServiceCatalogId::parse("catalog:workload")?,
        ServiceId::parse("payments")?,
        ApplicationId::parse("app:payments")?,
        None,
        SourceRef::parse("doc://catalog/payments")?,
    );
    let catalog = ServiceCatalogRef::new(
        ServiceCatalogId::parse("catalog:workload")?,
        vec![catalog_entry.clone()],
        CatalogCoverage::Complete,
    )?;
    let mapping = ApprovedMapping::new(
        "mapping:reviewed".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        SourceRef::parse("doc://mapping/reviewed")?,
        true,
    )?;
    let stack_member = resource("u04-mapped-member")?;
    let catalog_member = resource("u04-catalog-member")?;
    let inputs = [
        ApplicationMembershipInput::new(
            stack_member.clone(),
            "payments-api".to_owned(),
            ApplicationMembershipEvidence::new(
                vec![],
                vec![mapping.clone()],
                vec![],
                EvidenceCoverage::Complete,
                EvidenceCoverage::Complete,
            ),
        )?,
        ApplicationMembershipInput::new(
            catalog_member.clone(),
            "payments-api".to_owned(),
            ApplicationMembershipEvidence::new(
                vec![catalog_entry],
                vec![],
                vec![],
                EvidenceCoverage::Complete,
                EvidenceCoverage::Complete,
            ),
        )?,
    ];
    let grouped = group_applications(&inputs, &catalog, &[mapping], &[], &policy()?)?;
    let group = grouped
        .groups()
        .first()
        .ok_or("shared application group was not formed")?;
    ensure_eq!(group.members().len(), 2);
    ensure!(matches!(
        resolve_repository_ownership(&grouped, &stack_member, None, None),
        RepositoryOwnership::Assigned {
            provenance: ApplicationProvenance::ApprovedTagMapping { .. },
            ..
        }
    ));
    ensure!(matches!(
        resolve_repository_ownership(&grouped, &catalog_member, Some("app:tag"), Some("alice")),
        RepositoryOwnership::Unknown {
            tag: Some("app:tag"),
            author: Some("alice")
        }
    ));
    Ok(())
}

#[test]
fn verified_stack_precedes_catalog_in_mixed_group() -> Result<(), Box<dyn Error>> {
    let resource = resource("u04-mixed-stack-catalog")?;
    let declaration = CatalogEntry::new(
        ServiceCatalogId::parse("catalog:workload")?,
        ServiceId::parse("payments")?,
        ApplicationId::parse("app:payments")?,
        None,
        SourceRef::parse("doc://catalog/payments")?,
    );
    let catalog = ServiceCatalogRef::new(
        ServiceCatalogId::parse("catalog:workload")?,
        vec![declaration.clone()],
        CatalogCoverage::Complete,
    )?;
    let stack = StackRelationship::new(
        "stack:payments".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        vec![resource.clone()],
        SourceRef::parse("doc://stacks/payments")?,
    )?;
    let relation = StackRelationEvidence::new(
        "stack:payments".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        Relation::parse("ApplicationMember")?,
        SourceRef::parse("doc://stacks/payments")?,
    )?;
    let input = ApplicationMembershipInput::new(
        resource.clone(),
        "payments-api".to_owned(),
        ApplicationMembershipEvidence::new(
            vec![declaration],
            vec![],
            vec![relation],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        ),
    )?;
    let accepted = group_applications(&[input], &catalog, &[], &[stack], &policy()?)?;
    let group = accepted
        .groups()
        .first()
        .ok_or("mixed group was not formed")?;
    ensure!(
        group
            .provenance()
            .iter()
            .any(|item| matches!(item, ApplicationProvenance::DeclaredServiceCatalog { .. }))
    );
    ensure!(
        group
            .provenance()
            .iter()
            .any(|item| matches!(item, ApplicationProvenance::StackRelation { .. }))
    );
    ensure!(matches!(
        resolve_repository_ownership(&accepted, &resource, None, None),
        RepositoryOwnership::Assigned {
            application_id: "app:payments",
            provenance: ApplicationProvenance::StackRelation { stack_id, .. },
            lower_tag: None,
        } if stack_id == "stack:payments"
    ));
    Ok(())
}

#[test]
fn verified_mapping_wins_in_mixed_mapping_stack_group() -> Result<(), Box<dyn Error>> {
    let resource = resource("u04-mixed-mapping-stack")?;
    let mapping = ApprovedMapping::new(
        "mapping:reviewed".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        SourceRef::parse("doc://mapping/reviewed")?,
        true,
    )?;
    let stack = StackRelationship::new(
        "stack:payments".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        vec![resource.clone()],
        SourceRef::parse("doc://stacks/payments")?,
    )?;
    let relation = StackRelationEvidence::new(
        "stack:payments".to_owned(),
        ApplicationTarget::new(
            ApplicationId::parse("app:payments")?,
            ServiceId::parse("payments")?,
            None,
        ),
        Relation::parse("ApplicationMember")?,
        SourceRef::parse("doc://stacks/payments")?,
    )?;
    let input = ApplicationMembershipInput::new(
        resource.clone(),
        "payments-api".to_owned(),
        ApplicationMembershipEvidence::new(
            vec![],
            vec![mapping.clone()],
            vec![relation],
            EvidenceCoverage::Complete,
            EvidenceCoverage::Complete,
        ),
    )?;
    let catalog = ServiceCatalogRef::new(
        ServiceCatalogId::parse("catalog:workload")?,
        vec![],
        CatalogCoverage::Complete,
    )?;
    let accepted = group_applications(&[input], &catalog, &[mapping], &[stack], &policy()?)?;
    let group = accepted
        .groups()
        .first()
        .ok_or("mixed group was not formed")?;
    ensure!(matches!(
        group
            .members()
            .first()
            .ok_or("mixed member was not formed")?
            .provenance(),
        ApplicationProvenance::ApprovedTagMapping { mapping_id, source_ref }
            if mapping_id == "mapping:reviewed"
                && source_ref.as_str() == "doc://mapping/reviewed"
    ));
    ensure!(
        group
            .provenance()
            .iter()
            .any(|item| matches!(item, ApplicationProvenance::ApprovedTagMapping { .. }))
    );
    ensure!(
        group
            .provenance()
            .iter()
            .any(|item| matches!(item, ApplicationProvenance::StackRelation { .. }))
    );
    ensure!(matches!(
        resolve_repository_ownership(&accepted, &resource, None, None),
        RepositoryOwnership::Assigned {
            application_id: "app:payments",
            provenance: ApplicationProvenance::ApprovedTagMapping { mapping_id, source_ref },
            lower_tag: None,
        } if mapping_id == "mapping:reviewed"
            && source_ref.as_str() == "doc://mapping/reviewed"
    ));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 24,
        rng_seed: RngSeed::Fixed(0xA104_2026),
        ..ProptestConfig::default()
    })]

    #[test]
    fn application_view_publishes_only_trusted_mapping_or_stack_evidence(
        mapping_verified in any::<bool>(),
        stack_verified in any::<bool>(),
        case in 0_u8..24,
    ) {
        let resource = resource(&format!("u04-property-{case}"))
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let nodes = [resource.clone()];
        let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &[],
            evidence: &[],
        }).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let mapping = ApprovedMapping::new(
            format!("mapping:property-{case}"),
            ApplicationTarget::new(
                ApplicationId::parse("app:payments")
                    .map_err(|error| TestCaseError::fail(error.to_string()))?,
                ServiceId::parse("payments")
                    .map_err(|error| TestCaseError::fail(error.to_string()))?,
                None,
            ),
            SourceRef::parse("doc://mapping/property")
                .map_err(|error| TestCaseError::fail(error.to_string()))?,
            mapping_verified,
        ).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let mut stack_relationships = Vec::new();
        let mut stack_evidence = Vec::new();
        if stack_verified {
            stack_relationships.push(StackRelationship::new(
                format!("stack:property-{case}"),
                ApplicationTarget::new(
                    ApplicationId::parse("app:payments")
                        .map_err(|error| TestCaseError::fail(error.to_string()))?,
                    ServiceId::parse("payments")
                        .map_err(|error| TestCaseError::fail(error.to_string()))?,
                    None,
                ),
                vec![resource.clone()],
                SourceRef::parse("doc://stacks/property")
                    .map_err(|error| TestCaseError::fail(error.to_string()))?,
            ).map_err(|error| TestCaseError::fail(error.to_string()))?);
            stack_evidence.push(StackRelationEvidence::new(
                format!("stack:property-{case}"),
                ApplicationTarget::new(
                    ApplicationId::parse("app:payments")
                        .map_err(|error| TestCaseError::fail(error.to_string()))?,
                    ServiceId::parse("payments")
                        .map_err(|error| TestCaseError::fail(error.to_string()))?,
                    None,
                ),
                Relation::parse("ApplicationMember")
                    .map_err(|error| TestCaseError::fail(error.to_string()))?,
                SourceRef::parse("doc://stacks/property")
                    .map_err(|error| TestCaseError::fail(error.to_string()))?,
            ).map_err(|error| TestCaseError::fail(error.to_string()))?);
        }
        let input = ApplicationMembershipInput::new(
            resource.clone(),
            "payments-api".to_owned(),
            ApplicationMembershipEvidence::new(
                vec![],
                vec![mapping.clone()],
                stack_evidence,
                EvidenceCoverage::Complete,
                EvidenceCoverage::Complete,
            ),
        ).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let catalog = ServiceCatalogRef::new(
            ServiceCatalogId::parse("catalog:workload")
                .map_err(|error| TestCaseError::fail(error.to_string()))?,
            vec![],
            CatalogCoverage::Complete,
        ).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let approved_mappings = if mapping_verified { vec![mapping] } else { vec![] };
        let view = ApplicationView::from_inputs(
            &graph,
            &[input],
            SnapshotCoverage::Complete,
            &catalog,
            &approved_mappings,
            &stack_relationships,
            &policy().map_err(|error| TestCaseError::fail(error.to_string()))?,
        ).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let actual = view.repository_ownership_for(&resource, Some("app:tag"), Some("alice"));
        let expected_mapping_id = format!("mapping:property-{case}");
        let expected_stack_id = format!("stack:property-{case}");

        if mapping_verified {
            prop_assert!(matches!(
                actual,
                Some(RepositoryOwnership::Assigned {
                    application_id: "app:payments",
                    provenance: ApplicationProvenance::ApprovedTagMapping { mapping_id, .. },
                    lower_tag: Some("app:tag"),
                }) if mapping_id.as_str() == expected_mapping_id.as_str()
            ), "trusted mapping must be published over lower-priority evidence");
        } else if stack_verified {
            prop_assert!(matches!(
                actual,
                Some(RepositoryOwnership::Assigned {
                    application_id: "app:payments",
                    provenance: ApplicationProvenance::StackRelation { stack_id, .. },
                    lower_tag: Some("app:tag"),
                }) if stack_id.as_str() == expected_stack_id.as_str()
            ), "verified stack must be published when no mapping is trusted");
        } else {
            prop_assert_eq!(
                actual,
                Some(RepositoryOwnership::Unknown {
                    tag: Some("app:tag"),
                    author: Some("alice"),
                })
            );
        }
    }
}
