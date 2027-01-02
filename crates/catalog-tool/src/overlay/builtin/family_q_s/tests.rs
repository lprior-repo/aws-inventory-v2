use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use crate::classes::{DenyList, DenyReason};
use crate::overlay::{
    self, Binding, ContextSource, FixedValue, Identity, IdentityField, ItemSelector, MemberPath,
    OperationName, OperationOverlay, OverlayClass, Paginator, RequestRouting, Scope,
    ServiceOverlay, TagEndpointRequest, TagEndpointSelector, TokenPair,
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn operation<'a>(
    policies: &'a [ServiceOverlay],
    service: &str,
    operation: &str,
) -> Result<&'a OperationOverlay, Box<dyn std::error::Error>> {
    policies
        .iter()
        .find(|policy| policy.service() == service)
        .ok_or_else(|| format!("missing service {service}"))?
        .operations()
        .get(&OperationName::new(operation)?)
        .ok_or_else(|| format!("missing operation {service}/{operation}").into())
}

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.local/aws-models")
}

fn model_files(root: &Path) -> TestResult<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        collect_dir(&directory, &mut pending, &mut files)?;
    }
    Ok(files)
}

fn collect_dir(
    directory: &Path,
    pending: &mut Vec<PathBuf>,
    files: &mut Vec<PathBuf>,
) -> TestResult<()> {
    for entry in fs::read_dir(directory)? {
        let resolved_entry = entry?;
        let path = resolved_entry.path();
        if resolved_entry.file_type()?.is_dir() {
            pending.push(path);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            files.push(path);
        }
    }
    Ok(())
}

fn expected_services(excluded: &[&str]) -> TestResult<BTreeSet<String>> {
    let mut expected_services = BTreeSet::new();
    for entry in fs::read_dir(source().join("models"))? {
        let resolved_entry = entry?;
        let name = resolved_entry
            .file_name()
            .into_string()
            .map_err(|_| "non-UTF8 service name")?;
        if resolved_entry.file_type()?.is_dir()
            && name.as_str() >= "q"
            && name.as_str() < "t"
            && !excluded.contains(&name.as_str())
        {
            expected_services.insert(name);
        }
    }
    Ok(expected_services)
}

fn collect_operations(file: &Path, expected_operations: &mut BTreeSet<String>) -> TestResult<()> {
    let value: serde_json::Value = serde_json::from_slice(&fs::read(file)?)?;
    let shapes = value
        .get("shapes")
        .and_then(serde_json::Value::as_object)
        .ok_or("pinned model has no shapes")?;
    for (name, shape) in shapes {
        if shape.get("type").and_then(serde_json::Value::as_str) == Some("operation") {
            expected_operations.insert(
                name.rsplit('#')
                    .next()
                    .ok_or("missing shape name")?
                    .to_owned(),
            );
        }
    }
    Ok(())
}

fn model_operations(policy: &ServiceOverlay) -> TestResult<BTreeSet<String>> {
    let files = model_files(
        &source()
            .join("models")
            .join(policy.service())
            .join("service"),
    )?;
    let mut expected_operations = BTreeSet::new();
    for file in files {
        collect_operations(&file, &mut expected_operations)?;
    }
    Ok(expected_operations)
}

fn report_operation_diff(expected: &BTreeSet<String>, actual: &BTreeSet<String>) {
    let in_model_not_overlay = expected.difference(actual).collect::<Vec<_>>();
    let in_overlay_not_model = actual.difference(expected).collect::<Vec<_>>();
    eprintln!("sagemaker diff - in model not overlay: {in_model_not_overlay:?}");
    eprintln!("sagemaker diff - in overlay not model: {in_overlay_not_model:?}");
}

fn defer_reason(decision: &OperationOverlay) -> &str {
    match decision.defer_reason.as_deref() {
        Some(reason) => reason,
        None => "",
    }
}

#[test]
fn every_pinned_q_s_service_and_operation_has_an_explicit_decision() -> TestResult {
    let policies = super::overlays()?;
    let excluded = ["rds", "route-53", "s3", "sfn", "sns", "sqs", "sts"];
    assert_eq!(
        policies
            .iter()
            .map(|policy| policy.service().to_owned())
            .collect::<BTreeSet<_>>(),
        expected_services(&excluded)?
    );
    assert_eq!(policies.len(), 84);
    for policy in &policies {
        let expected_operations = model_operations(policy)?;
        assert!(!expected_operations.is_empty(), "{}", policy.service());
        let actual = policy
            .operations()
            .keys()
            .map(ToString::to_string)
            .collect::<BTreeSet<_>>();
        if actual != expected_operations {
            report_operation_diff(&expected_operations, &actual);
        }
        assert_eq!(actual, expected_operations, "{}", policy.service());
        for decision in policy.operations().values() {
            assert!(decision.class.is_some());
            if decision.class == Some(OverlayClass::Defer) {
                assert!(!defer_reason(decision).is_empty());
                assert_eq!(decision.identity, None);
                assert_eq!(decision.items, None);
            }
        }
    }
    Ok(())
}

#[test]
fn pinned_model_checker_accepts_every_callable_q_s_contract() -> TestResult {
    let policies = super::overlays()?;
    let checked = overlay::check_policies(&source(), &policies, &DenyList::builtin())?;
    let authored = policies
        .iter()
        .flat_map(|service| {
            service
                .operations()
                .iter()
                .filter(|(_, operation)| {
                    matches!(
                        operation.class,
                        Some(OverlayClass::Enumerate | OverlayClass::Expand)
                    )
                })
                .map(move |(operation, _)| (service.service().to_owned(), operation.to_string()))
        })
        .collect::<BTreeSet<_>>();
    let callable = checked
        .services()
        .iter()
        .flat_map(|service| {
            service.callable().iter().map(move |operation| {
                (
                    service.service().to_owned(),
                    operation.operation().to_owned(),
                )
            })
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(callable, authored);
    let permissions = operation(&policies, "ram", "ListPermissions")?;
    assert_eq!(
        permissions.fixed.get(&MemberPath::new("permissionType")?),
        Some(&FixedValue::String("CUSTOMER_MANAGED".to_owned()))
    );
    assert_eq!(
        permissions.fixed.get(&MemberPath::new("resourceOwner")?),
        Some(&FixedValue::String("SELF".to_owned()))
    );
    let applications = operation(&policies, "sso-admin", "ListApplications")?;
    assert_eq!(
        applications
            .bind
            .get(&MemberPath::new("Filter.ApplicationAccount")?),
        Some(&Binding::Account)
    );
    assert_eq!(
        applications.identity,
        Some(Identity::Arn(MemberPath::new("ApplicationArn")?))
    );
    let rules = operation(
        &policies,
        "route53-recovery-control-config",
        "ListSafetyRules",
    )?;
    let arms = ["ASSERTION.SafetyRuleArn", "GATING.SafetyRuleArn"]
        .into_iter()
        .map(|field| {
            let path = MemberPath::new(field)?;
            overlay::IdentityBranch::new(
                overlay::IdentityPredicate::Present(path.clone()),
                overlay::IdentityLeaf::Arn(path),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(
        rules.identity,
        Some(Identity::Choice(overlay::IdentityChoice::Discriminated(
            arms
        )))
    );
    assert_eq!(
        rules.bind.get(&MemberPath::new("ControlPanelArn")?),
        Some(&Binding::From {
            operation: OperationName::new("ListControlPanels")?,
            path: MemberPath::new("ControlPanelArn")?,
        })
    );
    Ok(())
}

#[test]
fn secret_content_billed_and_mutating_calls_cannot_be_authorized_by_projection() -> TestResult {
    let policies = super::overlays()?;
    for (service, name, reason) in [
        ("secrets-manager", "GetSecretValue", DenyReason::Secret),
        ("ssm", "GetParameter", DenyReason::Content),
        ("sagemaker", "ListAppImageConfigs", DenyReason::Secret),
        ("sagemaker-runtime", "InvokeEndpoint", DenyReason::Paid),
        ("rds-data", "ExecuteStatement", DenyReason::Paid),
        ("ses", "SendEmail", DenyReason::Mutating),
    ] {
        let decision = operation(&policies, service, name)?;
        assert_eq!(
            decision.class,
            Some(OverlayClass::Deny(reason)),
            "{service}/{name}"
        );
        assert_eq!(decision.identity, None);
        assert_eq!(decision.items, None);
        assert!(decision.queryable.is_empty());
    }
    Ok(())
}

#[test]
fn secrets_inventory_includes_planned_deletion_without_fetching_secret_values() -> TestResult {
    let policies = super::overlays()?;
    let decision = operation(&policies, "secrets-manager", "ListSecrets")?;
    assert_eq!(decision.class, Some(OverlayClass::Enumerate));
    assert_eq!(
        decision.identity,
        Some(Identity::Arn(MemberPath::selected("ARN")?))
    );
    assert_eq!(
        decision
            .fixed
            .get(&MemberPath::selected("IncludePlannedDeletion")?),
        Some(&FixedValue::Boolean(true))
    );
    assert_eq!(
        decision.paginator,
        Some(Paginator::Token(TokenPair {
            input: MemberPath::selected("NextToken")?,
            output: MemberPath::selected("NextToken")?,
            optional: false,
        }))
    );
    Ok(())
}

#[test]
fn s3_control_all_data_sources_and_global_mrap_routing_are_explicit() -> TestResult {
    let policies = super::super::overlays()?;
    let buckets = operation(&policies, "s3", "ListBuckets")?;
    assert_eq!(buckets.routing, RequestRouting::S3);
    let decision = operation(&policies, "s3-control", "ListAccessPoints")?;
    assert_eq!(decision.class, Some(OverlayClass::Enumerate));
    assert_eq!(
        decision.bind.get(&MemberPath::selected("AccountId")?),
        Some(&Binding::Account)
    );
    assert_eq!(decision.scope, Some(Scope::Region));
    assert_eq!(
        decision.fixed.get(&MemberPath::selected("DataSourceType")?),
        Some(&FixedValue::String("ALL".to_owned())),
    );
    let mrap = operation(&policies, "s3-control", "ListMultiRegionAccessPoints")?;
    assert_eq!(mrap.class, Some(OverlayClass::Enumerate));
    assert_eq!(mrap.scope, Some(Scope::Account));
    assert_eq!(
        mrap.routing,
        RequestRouting::S3MultiRegionAccessPoint {
            region: "us-west-2".to_owned(),
        }
    );
    let directory = operation(
        &policies,
        "s3-control",
        "ListAccessPointsForDirectoryBuckets",
    )?;
    assert_eq!(directory.routing, RequestRouting::S3ExpressControl);
    let outposts = operation(&policies, "s3-control", "ListRegionalBuckets")?;
    assert_eq!(outposts.routing, RequestRouting::S3Outposts);
    let access_points = operation(&policies, "s3-control", "ListAccessPoints")?;
    assert_eq!(access_points.routing, RequestRouting::S3Control);
    Ok(())
}

#[test]
fn supply_chain_dataset_expansion_keeps_both_identifiers_on_one_parent_row() -> TestResult {
    let policies = super::overlays()?;
    let decision = operation(&policies, "supplychain", "ListDataLakeDatasets")?;
    assert_eq!(decision.class, Some(OverlayClass::Expand));
    for (member, source) in [("instanceId", "instanceId"), ("namespace", "name")] {
        assert_eq!(
            decision.bind.get(&MemberPath::selected(member)?),
            Some(&Binding::From {
                operation: OperationName::new("ListDataLakeNamespaces")?,
                path: MemberPath::selected(source)?,
            })
        );
    }
    assert_eq!(
        decision.identity,
        Some(Identity::Arn(MemberPath::selected("arn")?))
    );
    Ok(())
}

#[test]
fn singleton_local_index_and_scalar_permission_set_arns_use_real_items() -> TestResult {
    let policies = super::overlays()?;
    let index = operation(&policies, "resource-explorer-2", "GetIndex")?;
    assert_eq!(index.items, Some(ItemSelector::Root));
    assert_eq!(
        index.identity,
        Some(Identity::Arn(MemberPath::selected("Arn")?))
    );
    let permissions = operation(&policies, "sso-admin", "ListPermissionSets")?;
    assert_eq!(
        permissions.identity,
        Some(Identity::Arn(MemberPath::selected("$")?))
    );
    assert_eq!(
        permissions.bind.get(&MemberPath::selected("InstanceArn")?),
        Some(&Binding::From {
            operation: OperationName::new("ListInstances")?,
            path: MemberPath::selected("InstanceArn")?,
        })
    );
    Ok(())
}

#[test]
fn incomplete_union_and_foreign_scope_enumerations_are_explicitly_noncallable() -> TestResult {
    let policies = super::overlays()?;
    for (service, name, reason) in [
        ("servicediscovery", "ListNamespaces", "DNS_PUBLIC"),
        ("resource-explorer-2", "ListIndexes", "per-item"),
    ] {
        let decision = operation(&policies, service, name)?;
        assert_eq!(decision.class, Some(OverlayClass::Defer));
        assert_eq!(decision.items, None);
        assert!(defer_reason(decision).contains(reason), "{service}/{name}");
    }
    Ok(())
}

#[test]
fn regional_lakes_and_all_retention_types_have_complete_native_request_contracts() -> TestResult {
    let policies = super::overlays()?;
    let lakes = operation(&policies, "securitylake", "ListDataLakes")?;
    assert_eq!(lakes.class, Some(OverlayClass::Enumerate));
    assert_eq!(lakes.scope, Some(Scope::Region));
    assert_eq!(
        lakes.bind.get(&MemberPath::selected("regions")?),
        Some(&Binding::RegionList)
    );
    let rules = operation(&policies, "rbin", "ListRules")?;
    assert_eq!(rules.class, Some(OverlayClass::Enumerate));
    assert_eq!(
        rules
            .branches
            .iter()
            .map(|branch| branch.discriminator.as_str())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(["EBS_VOLUME", "EBS_SNAPSHOT", "EC2_IMAGE"])
    );
    Ok(())
}

#[test]
fn s3_control_safe_details_use_reviewed_parent_identifiers_and_returned_arns() -> TestResult {
    let policies = super::overlays()?;
    for (name, parent, input, source, arn) in [
        (
            "GetStorageLensGroup",
            "ListStorageLensGroups",
            "Name",
            "Name",
            "StorageLensGroupArn",
        ),
        (
            "GetAccessGrant",
            "ListAccessGrants",
            "AccessGrantId",
            "AccessGrantId",
            "AccessGrantArn",
        ),
        (
            "GetAccessGrantsLocation",
            "ListAccessGrantsLocations",
            "AccessGrantsLocationId",
            "AccessGrantsLocationId",
            "AccessGrantsLocationArn",
        ),
    ] {
        let detail = operation(&policies, "s3-control", name)?;
        assert_eq!(detail.class, Some(OverlayClass::Expand));
        assert_eq!(detail.scope, Some(Scope::Region));
        assert_eq!(
            detail.identity,
            Some(Identity::Arn(MemberPath::selected(arn)?))
        );
        assert_eq!(
            detail.bind.get(&MemberPath::selected("AccountId")?),
            Some(&Binding::Account)
        );
        assert_eq!(
            detail.bind.get(&MemberPath::selected(input)?),
            Some(&Binding::From {
                operation: OperationName::new(parent)?,
                path: MemberPath::selected(source)?,
            })
        );
    }
    Ok(())
}
#[test]
fn generated_sso_assignments_keep_target_account_and_statuses_deferred() -> TestResult {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let policies = overlay::compile(&root, &source())?;
    let assignment = operation(&policies, "sso-admin", "ListAccountAssignments")?;
    let account_ids = operation(
        &policies,
        "sso-admin",
        "ListAccountsForProvisionedPermissionSet",
    )?;
    assert_eq!(
        account_ids.identity,
        Some(Identity::CorrelatedKey(vec![
            IdentityField::Request(MemberPath::selected("InstanceArn")?),
            IdentityField::Request(MemberPath::selected("PermissionSetArn")?),
            IdentityField::Selected(MemberPath::selected("$")?),
        ]))
    );
    assert_eq!(assignment.class, Some(OverlayClass::Expand));
    assert_eq!(
        assignment.identity,
        Some(Identity::CorrelatedKey(vec![
            IdentityField::Request(MemberPath::selected("InstanceArn")?),
            IdentityField::Request(MemberPath::selected("PermissionSetArn")?),
            IdentityField::Request(MemberPath::selected("AccountId")?),
            IdentityField::Selected(MemberPath::selected("PrincipalId")?),
            IdentityField::Selected(MemberPath::selected("PrincipalType")?),
        ]))
    );
    let account_source = OperationName::new("ListAccountsForProvisionedPermissionSet")?;
    for (member, source) in [
        ("InstanceArn", "InstanceArn"),
        ("PermissionSetArn", "PermissionSetArn"),
    ] {
        assert_eq!(
            assignment.bind.get(&MemberPath::selected(member)?),
            Some(&Binding::Context {
                operation: account_source.clone(),
                source: ContextSource::Request,
                path: MemberPath::selected(source)?,
            })
        );
    }
    assert_eq!(
        assignment.bind.get(&MemberPath::selected("AccountId")?),
        Some(&Binding::From {
            operation: account_source,
            path: MemberPath::selected("$")?,
        })
    );
    for name in [
        "ListAccountAssignmentCreationStatus",
        "ListAccountAssignmentDeletionStatus",
    ] {
        assert_eq!(
            operation(&policies, "sso-admin", name)?.class,
            Some(OverlayClass::Defer)
        );
    }
    Ok(())
}

#[test]
fn s3_files_mount_targets_expand_from_file_systems_never_from_access_points() -> TestResult {
    let policies = super::overlays()?;
    let mount_targets = operation(&policies, "s3files", "ListMountTargets")?;
    assert_eq!(mount_targets.class, Some(OverlayClass::Expand));
    assert_eq!(mount_targets.scope, Some(Scope::Region));
    assert_eq!(
        mount_targets
            .bind
            .get(&MemberPath::selected("fileSystemId")?),
        Some(&Binding::From {
            operation: OperationName::new("ListFileSystems")?,
            path: MemberPath::selected("fileSystemId")?,
        })
    );
    assert_eq!(
        mount_targets
            .bind
            .get(&MemberPath::selected("accessPointId")?),
        None
    );
    Ok(())
}

#[test]
fn sagemaker_associations_expand_from_every_modeled_source_arn() -> TestResult {
    let policies = super::overlays()?;
    let associations = operation(&policies, "sagemaker", "ListAssociations")?;
    assert_eq!(associations.class, Some(OverlayClass::Expand));
    assert_eq!(associations.bind.len(), 1);
    assert!(associations.fixed.is_empty());
    let parents = [
        ("ListActions", "ActionArn"),
        ("ListArtifacts", "ArtifactArn"),
        ("ListContexts", "ContextArn"),
        ("ListExperiments", "ExperimentArn"),
        ("ListTrialComponents", "TrialComponentArn"),
    ];
    let mut alternatives = Vec::new();
    for (name, field) in parents {
        let parent = operation(&policies, "sagemaker", name)?;
        let path = MemberPath::selected(field)?;
        assert_eq!(parent.class, Some(OverlayClass::Enumerate));
        assert_eq!(parent.identity, Some(Identity::Arn(path.clone())));
        alternatives.push(overlay::BindingAlternative {
            operation: OperationName::new(name)?,
            source: ContextSource::SelectedItem,
            path,
        });
    }
    assert_eq!(
        associations.bind.get(&MemberPath::selected("SourceArn")?),
        Some(&Binding::FromAny(alternatives))
    );
    assert_eq!(
        associations.identity,
        Some(Identity::Key(vec![
            MemberPath::selected("SourceArn")?,
            MemberPath::selected("DestinationArn")?,
            MemberPath::selected("AssociationType")?,
        ]))
    );
    assert_eq!(
        associations.items,
        Some(ItemSelector::parse("AssociationSummaries")?)
    );
    assert_eq!(
        associations.paginator,
        Some(Paginator::Token(TokenPair::new(
            MemberPath::selected("NextToken")?,
            MemberPath::selected("NextToken")?,
        )))
    );
    Ok(())
}

#[test]
fn s3_files_access_points_bind_canonical_file_system_id() -> TestResult {
    let policies = super::overlays()?;
    let access_points = operation(&policies, "s3files", "ListAccessPoints")?;
    assert_eq!(access_points.class, Some(OverlayClass::Expand));
    assert_eq!(access_points.scope, Some(Scope::Region));
    assert_eq!(
        access_points
            .bind
            .get(&MemberPath::selected("fileSystemId")?),
        Some(&Binding::From {
            operation: OperationName::new("ListFileSystems")?,
            path: MemberPath::selected("fileSystemId")?,
        })
    );
    Ok(())
}

#[test]
fn route53resolver_tags_use_key_value_selector_and_all_resource_parents() -> TestResult {
    let policies = super::overlays()?;
    let tags = operation(&policies, "route53resolver", "ListTagsForResource")?;
    assert_eq!(tags.class, Some(OverlayClass::Expand));
    assert_eq!(tags.items, Some(ItemSelector::Root));
    assert_eq!(tags.identity, None);
    assert!(tags.bind.is_empty());
    let endpoint = tags
        .tag_endpoint
        .as_ref()
        .ok_or("route53resolver ListTagsForResource lost its tag endpoint")?;
    assert_eq!(
        endpoint.selector,
        TagEndpointSelector::List {
            path: MemberPath::selected("Tags")?,
            key: MemberPath::selected("Key")?,
            value: MemberPath::selected("Value")?,
        }
    );
    assert_eq!(endpoint.parents.len(), 6);
    let expected_request = TagEndpointRequest::Member {
        input: MemberPath::selected("ResourceArn")?,
        parent: MemberPath::selected("Arn")?,
    };
    for parent in &endpoint.parents {
        assert_eq!(parent.request, expected_request);
    }
    let list_endpoints = OperationName::new("ListResolverEndpoints")?;
    assert!(
        endpoint
            .parents
            .iter()
            .any(|parent| parent.operation == list_endpoints)
    );
    Ok(())
}
