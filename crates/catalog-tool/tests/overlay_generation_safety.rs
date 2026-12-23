use catalog_tool::{
    classes::{self, Class, DenyList, OperationFacts},
    overlay::{
        self, Binding, CheckError, ItemSelector, MemberPath, OperationName, Origin, OverlayClass,
        ReviewDisposition, ServiceOverlay, ViolationRule,
        generate::{Generated, Generator},
    },
};
use serde_json::Value;
use std::{collections::BTreeSet, path::PathBuf, sync::LazyLock};

fn pinned_services() -> Result<BTreeSet<String>> {
    let models = source().join("models");
    let mut services = BTreeSet::new();
    for entry in std::fs::read_dir(&models)? {
        let path = entry?.path();
        let service_dir = path.join("service");
        if !service_dir.is_dir() {
            continue;
        }
        let directory_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("invalid pinned service directory name")?;
        let mut model_count = 0;
        for version in std::fs::read_dir(service_dir)? {
            let version = version?.path();
            if !version.is_dir() {
                continue;
            }
            for file in std::fs::read_dir(version)? {
                let file = file?.path();
                if file.extension().is_none_or(|extension| extension != "json") {
                    continue;
                }
                let value: Value = serde_json::from_reader(std::fs::File::open(file)?)?;
                let identity = model_service_identity(&value)?;
                assert_eq!(identity, directory_name, "pinned Smithy SDK identity");
                if !services.insert(identity.clone()) {
                    return Err(format!("duplicate pinned service identity: {identity}").into());
                }
                model_count += 1;
            }
        }
        if model_count == 0 {
            return Err(format!("no pinned Smithy model for {directory_name}").into());
        }
    }
    if services.is_empty() {
        return Err("pinned service roster is empty".into());
    }
    Ok(services)
}

fn model_service_identity(value: &Value) -> Result<String> {
    let service_shape = value
        .get("shapes")
        .and_then(Value::as_object)
        .and_then(|shapes| {
            shapes
                .values()
                .find(|shape| shape.get("type").and_then(Value::as_str) == Some("service"))
        })
        .ok_or("missing service shape")?;
    let sdk_id = service_shape
        .get("traits")
        .and_then(|traits| traits.get("aws.api#service"))
        .and_then(|trait_value| trait_value.get("sdkId"))
        .and_then(Value::as_str)
        .ok_or("missing AWS service sdkId")?;
    Ok(sdk_id.to_ascii_lowercase().replace(' ', "-"))
}

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
static MODELS: LazyLock<std::result::Result<Generator, String>> = LazyLock::new(|| {
    Generator::read(&source(), |values| Ok(values.keys().cloned().collect()))
        .map_err(|error| error.to_string())
});
static GENERATED: LazyLock<std::result::Result<Generated, String>> =
    LazyLock::new(|| generate_all().map_err(|error| error.to_string()));

fn source() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.local/aws-models")
}

fn generator() -> Result<&'static Generator> {
    match &*MODELS {
        Ok(generator) => Ok(generator),
        Err(reason) => Err(reason.as_str().into()),
    }
}

fn generated() -> Result<&'static Generated> {
    match &*GENERATED {
        Ok(generated) => Ok(generated),
        Err(reason) => Err(reason.as_str().into()),
    }
}

fn generate_all() -> Result<Generated> {
    generator()?.generate(&DenyList::builtin())
}

#[test]
#[ignore = "reads all pinned models; run the documented overlay-safety gate"]
fn given_all_pinned_models_when_generated_then_no_denied_operation_is_callable() -> Result {
    let generator = generator()?;
    let generated = generated()?;
    let expected = pinned_services()?;
    let model_services = generator.values().keys().cloned().collect::<BTreeSet<_>>();
    let generated_services = generated.files().keys().cloned().collect::<BTreeSet<_>>();
    let identities = generator
        .values()
        .values()
        .map(model_service_identity)
        .collect::<Result<BTreeSet<_>>>()?;
    assert_eq!(identities.len(), generator.values().len());
    assert_eq!(model_services, identities);
    assert_eq!(model_services, expected);
    assert_eq!(generated_services, identities);
    let deny = DenyList::builtin();
    for (service, value) in generator.values() {
        assert_denied_absent(service, value, generated, &deny)?;
    }
    Ok(())
}

fn assert_denied_absent(
    service: &str,
    value: &Value,
    generated: &Generated,
    deny: &DenyList<'_>,
) -> Result {
    let shapes = value
        .get("shapes")
        .and_then(Value::as_object)
        .ok_or("missing shapes")?;
    let policy = generated
        .policies()
        .iter()
        .find(|policy| policy.service() == service)
        .ok_or("missing generated service")?;
    for (id, shape) in shapes {
        if shape.get("type").and_then(Value::as_str) != Some("operation") {
            continue;
        }
        assert_denied_operation(service, id, policy, deny);
    }
    Ok(())
}

fn assert_denied_operation(service: &str, id: &str, policy: &ServiceOverlay, deny: &DenyList<'_>) {
    let name = id.rsplit_once('#').map_or(id, |(_, name)| name);
    let facts = OperationFacts {
        service,
        name,
        has_required_input: false,
        readonly: false,
    };
    if matches!(classes::classify(&facts, deny), Class::Denied(_)) {
        assert!(!policy.operations().contains_key(name), "{service}/{name}");
    }
}

#[test]
#[ignore = "reads all 436 pinned models; run the documented overlay-safety gate"]
fn given_generated_file_when_denied_operation_is_promoted_then_checker_rejects_it() -> Result {
    let mut text = generated()?
        .files()
        .get("ec2")
        .ok_or("missing ec2 file")?
        .clone();
    text.push_str("\n[operation.CreateVpc]\nclass = \"enumerate\"\n");
    let policy = ServiceOverlay::parse("ec2", &text, Origin::Generated)?;
    let error = match generator()?.check(&[policy], &DenyList::builtin()) {
        Err(error) => error,
        Ok(_) => return Err("tampered policy was accepted".into()),
    };
    match error.downcast_ref::<CheckError>() {
        Some(CheckError::Violations(violations)) => assert!(violations.iter().any(|violation| {
            violation.operation() == "CreateVpc"
                && violation.rule() == ViolationRule::OverlayPromotesDenied
        })),
        other => return Err(format!("unexpected checker failure: {other:?}").into()),
    }
    Ok(())
}

#[test]
#[ignore = "reads all 436 pinned models; run the documented overlay-safety gate"]
fn given_new_deny_when_regenerated_then_previous_callable_disappears_and_check_passes() -> Result {
    let (service, name) = first_callable()?;
    let text = format!("{service}/{name}\tsecret\n");
    let deny = DenyList::parse(&text)?;
    let selection = BTreeSet::from([service.to_owned()]);
    let next = Generator::read(&source(), |_| Ok(selection.clone()))?.generate(&deny)?;
    let policy = next
        .policies()
        .first()
        .ok_or("missing regenerated service")?;
    assert!(!policy.operations().contains_key(name));
    let checked = generator()?.check(next.policies(), &deny)?;
    assert_not_callable(&checked, name)?;
    Ok(())
}

fn assert_not_callable(checked: &overlay::CheckedOverlays, name: &str) -> Result {
    let reviewed = checked
        .services()
        .first()
        .ok_or("missing checked service")?;
    assert!(
        !reviewed
            .callable()
            .iter()
            .any(|operation| operation.operation() == name)
    );
    Ok(())
}

fn first_callable() -> Result<(&'static str, &'static str)> {
    for policy in generated()?.policies() {
        for (name, entry) in policy.operations() {
            if entry.class == Some(OverlayClass::Enumerate) {
                return Ok((policy.service(), name.as_str()));
            }
        }
    }
    Err("no generated callable candidate".into())
}

#[test]
#[ignore = "reads all 436 pinned models; run the documented overlay-safety gate"]
fn given_all_generated_services_when_merged_then_embedded_callable_plans_are_unchanged() -> Result {
    let baseline = generator()?.check(&overlay::embedded()?, &DenyList::builtin())?;
    let merged = overlay::with_generated(generated()?.policies().to_vec())?;
    let checked = generator()?.check(&merged, &DenyList::builtin())?;
    assert_embedded_unchanged(&baseline, &checked)?;
    assert_thin_slice(&checked)?;
    assert_comprehend_dataset_binding(&checked)
}

fn assert_embedded_unchanged(
    before: &overlay::CheckedOverlays,
    after: &overlay::CheckedOverlays,
) -> Result {
    for service in before.services() {
        let merged = after
            .services()
            .iter()
            .find(|entry| entry.service() == service.service())
            .ok_or("missing merged service")?;
        for operation in service.callable() {
            let next = merged
                .callable()
                .iter()
                .find(|next| next.operation() == operation.operation())
                .ok_or("missing original callable")?;
            assert_eq!(next, operation);
        }
    }
    Ok(())
}

fn assert_comprehend_dataset_binding(checked: &overlay::CheckedOverlays) -> Result {
    let dataset = checked
        .services()
        .iter()
        .find(|entry| entry.service() == "comprehend")
        .and_then(|review| {
            review
                .callable()
                .iter()
                .find(|entry| entry.operation() == "DescribeDataset")
        })
        .ok_or("DescribeDataset lost from the callable catalog")?;
    let plan = dataset.plan();
    assert_eq!(dataset.origin(), Origin::Generated);
    assert_eq!(plan.class, Some(OverlayClass::Expand));
    assert_eq!(plan.items, Some(ItemSelector::parse("DatasetProperties")?));
    assert_eq!(
        plan.bind,
        std::collections::BTreeMap::from([(
            MemberPath::new("DatasetArn")?,
            Binding::From {
                operation: OperationName::new("ListDatasets")?,
                path: MemberPath::new("DatasetArn")?,
            },
        )])
    );
    Ok(())
}

#[test]
#[ignore = "reads all 436 pinned models; run the documented overlay-safety gate"]
fn given_comprehend_expansion_when_denied_then_catalog_check_succeeds_without_it() -> Result {
    let root = tempfile::tempdir()?;
    std::fs::create_dir_all(root.path().join("catalog/overlay"))?;
    std::fs::write(
        root.path().join("catalog/overlay/generated.services"),
        "comprehend\n",
    )?;
    std::fs::write(
        root.path().join("catalog/must-deny.txt"),
        "comprehend/DescribeDataset\tsecret\n",
    )?;
    let checked = overlay::check(root.path(), &source())?;
    let comprehend = checked
        .services()
        .iter()
        .find(|entry| entry.service() == "comprehend")
        .ok_or("missing Comprehend review")?;
    assert!(
        !comprehend
            .callable()
            .iter()
            .any(|entry| entry.operation() == "DescribeDataset")
    );
    Ok(())
}

fn assert_thin_slice(checked: &overlay::CheckedOverlays) -> Result {
    for (service, name) in [
        ("ec2", "DescribeVpcs"),
        ("ec2", "DescribeSubnets"),
        ("ec2", "DescribeRegions"),
        ("sts", "GetCallerIdentity"),
    ] {
        let review = checked
            .services()
            .iter()
            .find(|entry| entry.service() == service)
            .ok_or("missing thin slice service")?;
        assert!(
            review
                .callable()
                .iter()
                .any(|entry| entry.operation() == name)
        );
    }
    assert_sts_denied(checked)
}

fn assert_sts_denied(checked: &overlay::CheckedOverlays) -> Result {
    let sts = checked
        .services()
        .iter()
        .find(|entry| entry.service() == "sts")
        .ok_or("missing sts")?;
    for name in [
        "GetDelegatedAccessToken",
        "GetFederationToken",
        "GetWebIdentityToken",
    ] {
        let decision = sts
            .decisions()
            .iter()
            .find(|entry| entry.operation() == name)
            .ok_or("missing STS decision")?;
        assert_secret(decision.disposition());
    }
    Ok(())
}

fn assert_secret(disposition: &ReviewDisposition) {
    assert_eq!(
        disposition,
        &ReviewDisposition::Denied {
            reason: "secret".to_owned()
        }
    );
}

#[test]
#[ignore = "reads all 436 pinned models; run the documented overlay-safety gate"]
fn given_all_pinned_models_when_generated_again_then_every_file_is_byte_identical() -> Result {
    assert_eq!(generated()?.files(), generate_all()?.files());
    Ok(())
}

#[test]
#[ignore = "reads all 436 pinned models; run the documented overlay-safety gate"]
fn given_reviewed_denials_and_defers_when_generated_then_safety_decisions_remain_authoritative()
-> Result {
    let proposals = generated()?;
    for reviewed in overlay::embedded()? {
        let policy = proposals
            .policies()
            .iter()
            .find(|policy| policy.service() == reviewed.service())
            .ok_or("missing generated service")?;
        assert_reviewed_safety(&reviewed, policy);
    }
    Ok(())
}

fn assert_reviewed_safety(reviewed: &ServiceOverlay, generated: &ServiceOverlay) {
    for (name, entry) in reviewed.operations() {
        let proposal = generated.operations().get(name);
        match entry.class {
            Some(OverlayClass::Deny(_)) => {
                assert!(proposal.is_none(), "{}/{}", reviewed.service(), name);
            }
            Some(OverlayClass::Defer) if entry.generation_blocker.is_none() => {
                assert!(
                    proposal.is_none_or(|entry| entry.class == Some(OverlayClass::Defer)),
                    "{}/{}",
                    reviewed.service(),
                    name
                );
            }
            _ => {}
        }
    }
}
