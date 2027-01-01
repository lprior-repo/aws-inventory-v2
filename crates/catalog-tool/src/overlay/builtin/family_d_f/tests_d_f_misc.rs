use crate::overlay;
use crate::overlay::{
    Binding, FixedValue, Identity, ItemSelector, MemberPath, OperationName, OverlayClass, Scope,
    ServiceOverlay,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn operation<'a>(
    policies: &'a [ServiceOverlay],
    service: &str,
    name: &str,
) -> Result<&'a crate::overlay::OperationOverlay, Box<dyn std::error::Error>> {
    policies
        .iter()
        .find(|policy| policy.service() == service)
        .and_then(|policy| policy.operations().get(&OperationName::new(name).ok()?))
        .ok_or_else(|| format!("missing policy {service}/{name}").into())
}

#[test]
fn public_checker_accepts_the_real_ecr_parent_and_composite_image_plan() -> TestResult {
    let policies = overlay::embedded()?;
    let plan = operation(&policies, "ecr", "DescribeImages")?;
    assert_eq!(plan.class, Some(OverlayClass::Expand));
    assert_eq!(plan.items, Some(ItemSelector::parse("imageDetails")?));
    assert_eq!(plan.scope, Some(Scope::Region));
    assert_eq!(
        plan.identity,
        Some(Identity::Key(vec![
            MemberPath::new("registryId")?,
            MemberPath::new("repositoryName")?,
            MemberPath::new("imageDigest")?,
        ]))
    );
    Ok(())
}

#[test]
fn given_both_search_engines_when_listing_domains_then_opensearch_retains_both() -> TestResult {
    let policies = overlay::embedded()?;
    let engine = MemberPath::new("EngineType")?;
    for (service, value) in [
        ("elasticsearch-service", Some("Elasticsearch")),
        ("opensearch", None),
    ] {
        let plan = operation(&policies, service, "ListDomainNames")?;
        assert_eq!(
            plan.fixed.get(&engine),
            value
                .map(|string_value| FixedValue::String(string_value.to_owned()))
                .as_ref()
        );
        assert_eq!(
            plan.identity,
            Some(Identity::Key(vec![MemberPath::new("DomainName")?]))
        );
    }
    Ok(())
}

#[test]
fn databrew_identity_uses_required_unique_names_not_optional_arns() -> TestResult {
    let policies = overlay::embedded()?;
    for name in ["ListJobs", "ListProjects", "ListRulesets", "ListSchedules"] {
        assert_eq!(
            operation(&policies, "databrew", name)?.identity,
            Some(Identity::Key(vec![MemberPath::new("Name")?]))
        );
    }
    Ok(())
}

#[test]
fn selected_scalar_helpers_preserve_strict_request_domains() -> TestResult {
    use super::support::{corr, karn, kkey, op, page, tok2};
    let children = |identity, paginator| op("ListChildren", "names", identity, paginator);
    let entry = children(kkey(&["$"]), page());
    let bound = entry.bind(&[("parent", "ListParents", "$")]).entry()?;
    assert_eq!(
        bound.1.identity,
        Some(Identity::Key(vec![MemberPath::selected("$")?]))
    );
    assert_eq!(
        bound.1.bind.get(&MemberPath::new("parent")?),
        Some(&Binding::From {
            operation: OperationName::new("ListParents")?,
            path: MemberPath::selected("$")?,
        })
    );
    assert_eq!(
        children(karn("$"), page()).entry()?.1.identity,
        Some(Identity::Arn(MemberPath::selected("$")?))
    );
    assert_eq!(
        entry.query(&["$"]).entry()?.1.queryable,
        vec![MemberPath::selected("$")?]
    );
    let error = overlay::NameError {
        value: "$".to_owned(),
    };
    assert_eq!(
        entry.bind(&[("$", "ListParents", "$")]).entry(),
        Err(error.clone())
    );
    assert_eq!(
        entry.inherit(&[("parent", "ListParents", "$")]).entry(),
        Err(error.clone())
    );
    assert_eq!(entry.integer("$", 10).entry(), Err(error.clone()));
    assert_eq!(
        children(corr(&["$"], &["$"]), page()).entry(),
        Err(error.clone())
    );
    assert_eq!(
        children(karn("Arn"), tok2("$", "nextToken")).entry(),
        Err(error.clone())
    );
    assert_eq!(
        children(karn("Arn"), tok2("nextToken", "$")).entry(),
        Err(error)
    );
    Ok(())
}
