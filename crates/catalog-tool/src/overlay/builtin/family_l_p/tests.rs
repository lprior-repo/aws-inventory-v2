use super::overlays;
use crate::{
    classes::DenyReason,
    overlay::{
        Binding, FixedValue, ItemSelector, OperationOverlay, OverlayClass, Paginator, Scope,
    },
};
use std::{collections::BTreeSet, error::Error, fs, path::Path};

type TestResult = Result<(), Box<dyn Error>>;

pub(super) fn operation(
    service: &str,
    operation: &str,
) -> Result<OperationOverlay, Box<dyn Error>> {
    let services = overlays()?;
    let selected = services
        .iter()
        .find(|entry| entry.service() == service)
        .ok_or("service is missing")?;
    selected
        .operations()
        .iter()
        .find(|(name, _)| name.as_str() == operation)
        .map(|(_, policy)| policy.clone())
        .ok_or_else(|| "operation is missing".into())
}

fn pinned_operations(root: &Path, service: &str) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let versions =
        fs::read_dir(root.join(service).join("service"))?.collect::<Result<Vec<_>, _>>()?;
    assert_eq!(
        versions.len(),
        1,
        "pinned service has changed versions: {service}"
    );
    let version = versions.first().ok_or("missing version directory")?;
    let files = fs::read_dir(version.path())?.collect::<Result<Vec<_>, _>>()?;
    let models = files
        .iter()
        .filter(|file| file.path().extension().is_some_and(|ext| ext == "json"))
        .collect::<Vec<_>>();
    assert_eq!(
        models.len(),
        1,
        "pinned service has changed model count: {service}"
    );
    let file = models.first().ok_or("missing Smithy model")?;
    let model: serde_json::Value = serde_json::from_slice(&fs::read(file.path())?)?;
    let shapes = model
        .get("shapes")
        .and_then(serde_json::Value::as_object)
        .ok_or("missing Smithy shapes")?;
    Ok(shapes
        .iter()
        .filter(|(_, shape)| {
            shape.get("type").and_then(serde_json::Value::as_str) == Some("operation")
        })
        .filter_map(|(name, _)| name.split_once('#').map(|(_, local)| local.to_owned()))
        .collect())
}

#[test]
fn given_pinned_models_when_policies_load_then_every_partition_operation_has_a_disposition()
-> TestResult {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.local/aws-models/models");
    let mut expected = BTreeSet::new();
    for entry in fs::read_dir(&root)? {
        let resolved_entry = entry?;
        let name = resolved_entry
            .file_name()
            .into_string()
            .map_err(|_| "non-UTF8 model directory")?;
        if in_l_p_partition(&name) {
            expected.insert(name);
        }
    }
    let policies = overlays()?;
    let actual = policies
        .iter()
        .map(|service| service.service().to_owned())
        .collect::<BTreeSet<_>>();
    assert_eq!(actual, expected);
    assert_eq!(policies.len(), 96);
    for policy in &policies {
        let next_actual = policy
            .operations()
            .keys()
            .map(|name| name.as_str().to_owned())
            .collect();
        assert_eq!(
            pinned_operations(&root, policy.service())?,
            next_actual,
            "{}",
            policy.service()
        );
        for operation in policy.operations().values() {
            assert_disposition(operation)?;
        }
    }
    assert_eq!(
        policies
            .iter()
            .map(|service| service.operations().len())
            .sum::<usize>(),
        3587
    );
    Ok(())
}

fn in_l_p_partition(name: &str) -> bool {
    name >= "l" && name < "q" && name != "lambda" && name != "organizations"
}

fn assert_disposition(operation: &crate::overlay::OperationOverlay) -> TestResult {
    assert_ne!(operation.class, None);
    if operation.class == Some(OverlayClass::Defer) {
        assert!(
            operation
                .defer_reason
                .as_ref()
                .is_some_and(|reason| !reason.is_empty())
        );
    }
    Ok(())
}

fn assert_callable_plans(
    service: &crate::overlay::ServiceOverlay,
    diagnostics: &mut Vec<String>,
) -> TestResult {
    for (name, policy) in service.operations().iter() {
        assert_callable_plan(service.service(), name, policy, diagnostics)?;
    }
    Ok(())
}

fn assert_callable_plan(
    service: &str,
    name: &crate::overlay::OperationName,
    policy: &OperationOverlay,
    diagnostics: &mut Vec<String>,
) -> TestResult {
    if !matches!(
        policy.class,
        Some(OverlayClass::Enumerate | OverlayClass::Expand)
    ) {
        return Ok(());
    }
    if policy.items.is_none() {
        diagnostics.push(format!("L-P missing items: {service}/{name}"));
    }
    assert!(policy.items.is_some());
    if policy.scope.is_none() {
        diagnostics.push(format!("L-P missing scope: {service}/{name}"));
    }
    assert!(policy.scope.is_some());
    if policy.paginator.is_none() {
        diagnostics.push(format!("L-P missing paginator: {service}/{name}"));
    }
    assert!(policy.paginator.is_some());
    if let Some(endpoint) = &policy.tag_endpoint {
        assert!(!endpoint.parents.is_empty());
        assert!(policy.identity.is_none());
    } else {
        assert!(policy.identity.is_some());
        assert!(!policy.queryable.is_empty());
    }
    Ok(())
}

#[test]
fn given_credential_bearing_responses_when_reviewed_then_the_whole_call_is_denied() -> TestResult {
    let cases = [
        ("lightsail", "GetRelationalDatabases"),
        ("mediapackage", "ListChannels"),
        ("mediaconvert", "ListJobTemplates"),
        ("mwaa", "GetEnvironment"),
        ("pca-connector-scep", "GetChallengePassword"),
    ];
    for (service, name) in cases {
        let policy = operation(service, name)?;
        assert_eq!(
            policy.class,
            Some(OverlayClass::Deny(DenyReason::Secret)),
            "{service}/{name}"
        );
        assert_eq!(policy.items, None);
        assert_eq!(policy.identity, None);
    }
    Ok(())
}

#[test]
fn given_nested_pinpoint_items_when_enumerated_then_continuation_uses_the_nested_response_token()
-> TestResult {
    let policy = operation("pinpoint", "GetApps")?;
    assert_eq!(
        policy.items,
        Some(ItemSelector::parse("ApplicationsResponse.Item")?)
    );
    let Some(Paginator::Token(pair)) = policy.paginator else {
        return Err("missing paginator".into());
    };
    assert_eq!(pair.input.as_str(), "Token");
    assert_eq!(pair.output.as_str(), "ApplicationsResponse.NextToken");
    Ok(())
}

#[test]
fn given_channel_discovery_when_listing_origin_endpoints_then_both_inputs_bind_to_the_same_parent()
-> TestResult {
    let policy = operation("mediapackagev2", "ListOriginEndpoints")?;
    assert_eq!(policy.class, Some(OverlayClass::Expand));
    assert_eq!(policy.bind.len(), 2);
    for (input, member) in [
        ("ChannelGroupName", "ChannelGroupName"),
        ("ChannelName", "ChannelName"),
    ] {
        let binding = policy
            .bind
            .get(&crate::overlay::MemberPath::new(input)?)
            .ok_or("missing binding")?;
        let Binding::From { operation, path } = binding else {
            return Err("wrong binding kind".into());
        };
        assert_eq!(operation.as_str(), "ListChannels");
        assert_eq!(path.as_str(), member);
    }
    Ok(())
}

#[test]
fn given_summary_only_certificate_read_when_enumerated_then_expanded_details_are_explicitly_disabled()
-> TestResult {
    let policy = operation("lightsail", "GetCertificates")?;
    assert_eq!(
        policy.fixed.get(&crate::overlay::MemberPath::new(
            "includeCertificateDetails"
        )?),
        Some(&FixedValue::Boolean(false))
    );
    assert_eq!(policy.class, Some(OverlayClass::Enumerate));
    Ok(())
}

#[test]
fn given_safe_metadata_resources_when_loaded_then_all_callable_plans_have_complete_execution_fields()
-> TestResult {
    let policies = overlays()?;
    let mut diagnostics = Vec::new();
    for service in &policies {
        assert_callable_plans(service, &mut diagnostics)?;
    }
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(
        operation("networkmanager", "DescribeGlobalNetworks")?.scope,
        Some(Scope::Account)
    );
    assert_eq!(
        operation("migrationhub-config", "DescribeHomeRegionControls")?.scope,
        Some(Scope::HomeRegion)
    );
    Ok(())
}

#[test]
fn given_discovered_lightsail_disk_when_described_then_the_read_uses_its_name_and_retains_arn_identity()
-> TestResult {
    let policy = operation("lightsail", "GetDisk")?;
    assert_eq!(policy.class, Some(OverlayClass::Expand));
    assert_eq!(policy.items, Some(ItemSelector::parse("disk")?));
    assert_eq!(policy.paginator, Some(Paginator::None));
    let binding = policy
        .bind
        .get(&crate::overlay::MemberPath::new("diskName")?)
        .ok_or("missing disk parent binding")?;
    let Binding::From { operation, path } = binding else {
        return Err("wrong binding kind".into());
    };
    assert_eq!(operation.as_str(), "GetDisks");
    assert_eq!(path.as_str(), "name");
    assert_eq!(
        policy.identity,
        Some(crate::overlay::Identity::Arn(
            crate::overlay::MemberPath::new("arn")?,
        ))
    );
    Ok(())
}
