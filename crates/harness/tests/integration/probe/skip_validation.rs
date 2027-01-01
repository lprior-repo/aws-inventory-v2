use super::{TestResult, catalog};
use catalog_tool::overlay::{NameError, Origin, OverlayError, ServiceOverlay};
use catalog_tool::runtime_catalog::RuntimeCatalogCompileError;
use catalog_tool::{kind_map, names, overlay};
use inventory_core::catalog::runtime::RuntimeCatalog;

const ENTRY: &str =
    "[operation.ListIdentityPools]\nclass = \"enumerate\"\nskip = [\"DescribeIdentityPool\"]\n";
const SERVICE: &str = "cognito-identity";
const PARENT: &str = "ListIdentityPools";
const CHILD: &str = "DescribeIdentityPool";
const SYNC_OPERATION: &str = "GetIdentityPoolConfiguration";
const CHILD_KIND: &str = "AWS::ApiOnly::IdentityPoolChild";
const OTHER_KIND: &str = "AWS::ApiOnly::IdentityOther";
const PARENT_KIND: &str = "AWS::ApiOnly::IdentityPool";

const STS: (&str, &str, &str, &[&str]) = ("sts", "sts", "2011-06-15", &["GetCallerIdentity"]);
const EC2: (&str, &str, &str, &[&str]) = ("ec2", "ec2", "2016-11-15", &["DescribeRegions"]);
const IDENTITY: (&str, &str, &str, &[&str]) = (SERVICE, SERVICE, "2014-06-30", &[PARENT, CHILD]);
const SYNC: (&str, &str, &str, &[&str]) = (
    "cognito-sync",
    "cognito-sync",
    "2014-06-30",
    &[SYNC_OPERATION],
);

const API_KINDS: &[kind_map::ApiOnlyMapping<'static>] = &[
    kind_map::ApiOnlyMapping {
        kind: "AWS::ApiOnly::IdentityAccount",
        reason: "Bootstrap",
    },
    kind_map::ApiOnlyMapping {
        kind: "AWS::ApiOnly::IdentityRegion",
        reason: "Bootstrap",
    },
    kind_map::ApiOnlyMapping {
        kind: "AWS::ApiOnly::IdentityPool",
        reason: "Skip contract",
    },
    kind_map::ApiOnlyMapping {
        kind: CHILD_KIND,
        reason: "Additional emission contract",
    },
    kind_map::ApiOnlyMapping {
        kind: OTHER_KIND,
        reason: "Skip kind contract",
    },
    kind_map::ApiOnlyMapping {
        kind: "AWS::ApiOnly::IdentitySync",
        reason: "Cross-service contract",
    },
];

const BOOTSTRAPS: &[kind_map::BootstrapMapping<'static>] = &[
    kind_map::BootstrapMapping::AccountIdentity {
        service: "sts",
        operation: "GetCallerIdentity",
        account_path: "Account",
    },
    kind_map::BootstrapMapping::RegionDiscovery {
        service: "ec2",
        operation: "DescribeRegions",
        regions_path: "Regions",
        region_name_path: "RegionName",
        opt_in_status_path: None,
    },
];

fn scoped_plan(
    scope: overlay::Scope,
    items: &str,
    identity: &str,
) -> TestResult<overlay::OperationOverlay> {
    let mut plan = overlay::OperationOverlay::default();
    plan.class = Some(overlay::OverlayClass::Enumerate);
    plan.scope = Some(scope);
    plan.items = Some(overlay::ItemSelector::parse(items)?);
    plan.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
        identity,
    )?]));
    Ok(plan)
}

fn parent_plan(
    evidence: Option<&overlay::SkipEvidence>,
    additional: bool,
) -> TestResult<overlay::OperationOverlay> {
    let mut plan = scoped_plan(overlay::Scope::Region, "IdentityPools", "IdentityPoolId")?;
    if let Some(present_evidence) = evidence {
        let child = overlay::OperationName::new(CHILD)?;
        plan.skip.push(child.clone());
        plan.skip_evidence.insert(child, present_evidence.clone());
    }
    if additional {
        plan.additional_resources
            .push(overlay::ResourceEmission::new(
                "child",
                overlay::ItemSelector::parse("IdentityPools")?,
                overlay::Identity::Key(vec![overlay::MemberPath::new("IdentityPoolId")?]),
            ));
    }
    Ok(plan)
}

fn expand_plan(binding: overlay::Binding) -> TestResult<overlay::OperationOverlay> {
    let mut plan = overlay::OperationOverlay::default();
    plan.class = Some(overlay::OverlayClass::Expand);
    plan.scope = Some(overlay::Scope::Region);
    plan.items = Some(overlay::ItemSelector::parse("$")?);
    plan.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
        "IdentityPoolId",
    )?]));
    plan.paginator = Some(overlay::Paginator::None);
    plan.bind
        .insert(overlay::MemberPath::new("IdentityPoolId")?, binding);
    Ok(plan)
}

fn child_binding() -> TestResult<overlay::Binding> {
    Ok(overlay::Binding::From {
        operation: overlay::OperationName::new(PARENT)?,
        path: overlay::MemberPath::new("IdentityPoolId")?,
    })
}

fn kinds(
    child_kind: &'static str,
    additional: bool,
    bootstrap: Option<kind_map::BootstrapMapping<'static>>,
) -> TestResult<kind_map::KindMap> {
    let additional_mapping = [kind_map::AdditionalEmissionMapping {
        service: SERVICE,
        operation: PARENT,
        emitter_key: "child",
        kind: CHILD_KIND,
    }];
    let mut bootstraps = BOOTSTRAPS.to_vec();
    if let Some(present_bootstrap) = bootstrap {
        let purpose = std::mem::discriminant(&present_bootstrap);
        bootstraps.retain(|entry| std::mem::discriminant(entry) != purpose);
        bootstraps.push(present_bootstrap);
    }
    Ok(kind_map::MappingSource {
        api_only: API_KINDS,
        operations: &[
            kind_map::OperationMapping {
                service: "sts",
                operation: "GetCallerIdentity",
                kind: "AWS::ApiOnly::IdentityAccount",
            },
            kind_map::OperationMapping {
                service: "ec2",
                operation: "DescribeRegions",
                kind: "AWS::ApiOnly::IdentityRegion",
            },
            kind_map::OperationMapping {
                service: SERVICE,
                operation: PARENT,
                kind: "AWS::ApiOnly::IdentityPool",
            },
            kind_map::OperationMapping {
                service: SERVICE,
                operation: CHILD,
                kind: child_kind,
            },
            kind_map::OperationMapping {
                service: "cognito-sync",
                operation: SYNC_OPERATION,
                kind: "AWS::ApiOnly::IdentitySync",
            },
        ],
        bootstraps: &bootstraps,
        additional_emissions: if additional { &additional_mapping } else { &[] },
        ..kind_map::MappingSource::default()
    }
    .compile(&names::Exceptions::none())?)
}

fn pools(
    evidence: Option<&overlay::SkipEvidence>,
    child_kind: &'static str,
    additional: bool,
    bootstrap: Option<kind_map::BootstrapMapping<'static>>,
    cross: bool,
    child: impl Fn(&mut overlay::OperationOverlay),
) -> TestResult<Vec<u8>> {
    let kinds = kinds(child_kind, additional, bootstrap)?;
    let mut services = vec![STS, EC2, IDENTITY];
    if cross {
        services.push(SYNC);
    }
    catalog::compile_services_with_kinds(
        &services,
        |service, operation, plan| {
            match (service, operation) {
                (SERVICE, PARENT) => *plan = parent_plan(evidence, additional)?,
                (SERVICE, CHILD) => {
                    *plan = expand_plan(child_binding()?)?;
                    child(plan);
                }
                ("cognito-sync", SYNC_OPERATION) => {
                    *plan = expand_plan(overlay::Binding::FromService {
                        service: SERVICE.into(),
                        operation: overlay::OperationName::new(PARENT)?,
                        path: overlay::MemberPath::new("IdentityPoolId")?,
                    })?;
                }
                _ => {}
            }
            Ok(())
        },
        &kinds,
    )
}

fn receipt(catalog: &RuntimeCatalog<'_>) -> TestResult<overlay::SkipEvidence> {
    let fingerprint = overlay::SkipEvidence::fingerprint(catalog, SERVICE, PARENT, CHILD)?;
    Ok(overlay::SkipEvidence::new(
        SERVICE,
        PARENT,
        CHILD,
        &fingerprint,
        "seeded members and raw values",
        1,
        "2026-11-24",
    )?)
}

#[test]
fn given_hand_written_skip_without_evidence_when_parsed_then_evidence_error_is_returned()
-> TestResult {
    for (origin, reviewer) in [(Origin::Hand, "reviewer"), (Origin::Generated, "generated")] {
        let text =
            format!("format = 1\nreviewed = \"2026-11-24\"\nreviewer = \"{reviewer}\"\n{ENTRY}");
        let error = ServiceOverlay::parse("example", &text, origin)
            .err()
            .ok_or("skip without evidence accepted")?;
        assert!(matches!(
            error,
            OverlayError::Name(NameError { value })
                if value == "skip_evidence: each skip requires compared, positive resources, and when"
        ));
    }
    Ok(())
}

#[test]
fn given_receipt_for_another_pair_when_compiled_then_no_skip_is_authorized() -> TestResult {
    let base = pools(None, PARENT_KIND, false, None, false, |_| {})?;
    let catalog = RuntimeCatalog::from_bytes(&base)?;
    let mut evidence = receipt(&catalog)?;
    assert!(pools(Some(&evidence), PARENT_KIND, false, None, false, |_| {}).is_ok());
    evidence.list = overlay::OperationName::new("DescribeRegions")?;
    assert!(pools(Some(&evidence), PARENT_KIND, false, None, false, |_| {}).is_err());
    Ok(())
}

#[test]
fn given_catalog_inputs_changed_when_compiled_then_the_old_receipt_cannot_authorize_skip()
-> TestResult {
    let old = pools(None, CHILD_KIND, false, None, false, |_| {})?;
    let old_catalog = RuntimeCatalog::from_bytes(&old)?;
    let stale = receipt(&old_catalog)?;
    assert!(pools(Some(&stale), CHILD_KIND, true, None, false, |_| {}).is_err());
    let current = pools(None, CHILD_KIND, true, None, false, |_| {})?;
    let catalog = RuntimeCatalog::from_bytes(&current)?;
    let fresh = receipt(&catalog)?;
    let accepted = pools(Some(&fresh), CHILD_KIND, true, None, false, |_| {})?;
    let resolved_catalog = RuntimeCatalog::from_bytes(&accepted)?;
    let parent = resolved_catalog
        .lookup(SERVICE, PARENT)
        .ok_or("parent missing")?;
    assert_eq!(parent.skips(), &[Box::<str>::from(CHILD)]);
    Ok(())
}

#[test]
fn given_child_only_tag_source_when_compiled_then_skip_is_refused() -> TestResult {
    let tags = overlay::MemberPath::new("IdentityPoolTags")?;
    let child_tags = |plan: &mut overlay::OperationOverlay| {
        plan.tags = Some(tags.clone());
    };
    let base = pools(None, PARENT_KIND, false, None, false, &child_tags)?;
    let catalog = RuntimeCatalog::from_bytes(&base)?;
    let parent = catalog.lookup(SERVICE, PARENT).ok_or("parent missing")?;
    let child = catalog.lookup(SERVICE, CHILD).ok_or("child missing")?;
    assert!(parent.resource_emissions().primary().tags().is_none());
    assert!(child.resource_emissions().primary().tags().is_some());
    let receipt = receipt(&catalog)?;
    let error = pools(Some(&receipt), PARENT_KIND, false, None, false, &child_tags)
        .err()
        .ok_or("child tag source silently removed")?;
    assert!(matches!(
        error.downcast_ref::<RuntimeCatalogCompileError>(),
        Some(RuntimeCatalogCompileError::CapabilityContext { path, .. })
            if path.contains("tag source") && path.contains(CHILD)
    ));
    Ok(())
}

#[test]
fn given_discovery_only_child_branch_when_compiled_then_skip_is_refused() -> TestResult {
    use overlay::{Emission, ExecutionBranch, OperationOverlay, Scope};
    let child_branches = |plan: &mut OperationOverlay| {
        plan.branches = [
            ("metadata", Emission::EmitMetadata),
            ("discovery", Emission::DiscoveryOnly),
        ]
        .into_iter()
        .map(|(name, emission)| ExecutionBranch {
            discriminator: name.into(),
            fixed: Default::default(),
            bind: Default::default(),
            emission: Some(emission),
            row_policy: None,
            scope: Scope::Region,
            request_region: None,
        })
        .collect();
    };
    let base = pools(None, PARENT_KIND, false, None, false, &child_branches)?;
    let catalog = RuntimeCatalog::from_bytes(&base)?;
    let child = catalog.lookup(SERVICE, CHILD).ok_or("child missing")?;
    assert!(child.branches().iter().any(|branch| {
        child.effective_emission(Some(branch))
            == inventory_core::catalog::runtime::Emission::DiscoveryOnly
    }));
    let receipt = receipt(&catalog)?;
    let error = pools(
        Some(&receipt),
        PARENT_KIND,
        false,
        None,
        false,
        &child_branches,
    )
    .err()
    .ok_or("skip accepted a discovery-only child branch")?;
    assert!(matches!(
        error.downcast_ref::<RuntimeCatalogCompileError>(),
        Some(RuntimeCatalogCompileError::CapabilityContext { path, .. })
            if path == "skip DescribeIdentityPool branch resource scope or emission differs"
    ));
    Ok(())
}

#[test]
fn given_cross_service_consumer_when_compiled_then_local_skip_keeps_its_identity() -> TestResult {
    let base = pools(None, PARENT_KIND, false, None, true, |_| {})?;
    let catalog = RuntimeCatalog::from_bytes(&base)?;
    let receipt = receipt(&catalog)?;
    let bytes = pools(Some(&receipt), PARENT_KIND, false, None, true, |_| {})?;
    let resolved_catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let parent = resolved_catalog
        .lookup(SERVICE, PARENT)
        .ok_or("parent missing")?;
    assert_eq!(parent.skips(), &[Box::<str>::from(CHILD)]);
    assert!(
        resolved_catalog
            .lookup("cognito-sync", SYNC_OPERATION)
            .is_some()
    );
    Ok(())
}

#[test]
fn given_bootstrap_carrier_when_generating_catalog_then_skip_is_refused_before_encoding()
-> TestResult {
    use kind_map::BootstrapMapping;
    let base = pools(None, CHILD_KIND, false, None, false, |_| {})?;
    let catalog = RuntimeCatalog::from_bytes(&base)?;
    let receipt = receipt(&catalog)?;
    for bootstrap in [
        BootstrapMapping::AccountIdentity {
            service: SERVICE,
            operation: PARENT,
            account_path: "NextToken",
        },
        BootstrapMapping::RegionDiscovery {
            service: SERVICE,
            operation: PARENT,
            regions_path: "IdentityPools",
            region_name_path: "IdentityPoolId",
            opt_in_status_path: None,
        },
    ] {
        let result = pools(
            Some(&receipt),
            CHILD_KIND,
            false,
            Some(bootstrap),
            false,
            |_| {},
        );
        let error = result.err().ok_or("bootstrap carrier was authorized")?;
        assert!(matches!(
            error.downcast_ref::<RuntimeCatalogCompileError>(),
            Some(RuntimeCatalogCompileError::CapabilityContext { operation, .. })
                if operation == "skip"
        ));
    }
    Ok(())
}

#[test]
fn given_different_kind_skip_when_compiled_then_kind_loss_is_refused() -> TestResult {
    let base = pools(None, CHILD_KIND, false, None, false, |_| {})?;
    let catalog = RuntimeCatalog::from_bytes(&base)?;
    let receipt = receipt(&catalog)?;
    let error = pools(Some(&receipt), OTHER_KIND, false, None, false, |_| {})
        .err()
        .ok_or("child kind loss accepted")?;
    assert!(matches!(
        error.downcast_ref::<RuntimeCatalogCompileError>(),
        Some(RuntimeCatalogCompileError::CapabilityContext { operation, .. })
            if operation == "skip"
    ));
    Ok(())
}
