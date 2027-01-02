use super::*;
struct VersionCase {
    parent_op: &'static str,
    child_op: &'static str,
    parent_items: &'static str,
    child_items: &'static str,
    request_name: &'static str,
    selected_name: &'static str,
    child_kind: &'static str,
    parent_kind: &'static str,
}

const VERSION_CASES: &[VersionCase] = &[
    VersionCase {
        parent_op: "ListPackages",
        child_op: "ListPackageVersions",
        parent_items: "packageSummaries",
        child_items: "packageVersionSummaries",
        request_name: "packageName",
        selected_name: "versionName",
        child_kind: "AWS::IoT::SoftwarePackageVersion",
        parent_kind: "AWS::IoT::SoftwarePackage",
    },
    VersionCase {
        parent_op: "ListPolicies",
        child_op: "ListPolicyVersions",
        parent_items: "policies",
        child_items: "policyVersions",
        request_name: "policyName",
        selected_name: "versionId",
        child_kind: "AWS::ApiOnly::IoTPolicyVersion",
        parent_kind: "AWS::IoT::Policy",
    },
    VersionCase {
        parent_op: "ListProvisioningTemplates",
        child_op: "ListProvisioningTemplateVersions",
        parent_items: "templates",
        child_items: "versions",
        request_name: "templateName",
        selected_name: "versionId",
        child_kind: "AWS::ApiOnly::IoTProvisioningTemplateVersion",
        parent_kind: "AWS::IoT::ProvisioningTemplate",
    },
];

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_identically_named_versions_when_bound_under_two_iot_parents_then_rows_and_edges_never_collapse()
-> TestResult {
    let catalog = fixture::catalog()?;
    for case in VERSION_CASES {
        run_version_case(&catalog, case).await?;
    }
    Ok(())
}

async fn run_version_case(catalog: &RuntimeCatalog<'_>, case: &VersionCase) -> TestResult {
    let parent = fixture::plan(catalog, "iot", case.parent_op)?;
    let child = fixture::plan(catalog, "iot", case.child_op)?;
    let mut scenario = Scenario::new(catalog, case.child_op).await?;
    scenario.seed(parent).await?;
    let lease = scenario.claim(case.parent_op).await?;
    let request = scenario.request(parent, &lease)?;
    let parents = ["parent-a", "parent-b"]
        .into_iter()
        .map(|name| version_parent(case.request_name, name))
        .collect::<Vec<_>>();
    scenario
        .apply(
            catalog,
            parent,
            lease,
            &request,
            &serde_json::to_vec(&json!({case.parent_items:parents}))?,
        )
        .await?;
    let mut progress = VersionProgress::default();
    let paged = !child.pagination().tokens.is_empty();
    for _ in 0..(if paged { 4 } else { 2 }) {
        scenario = run_version_page(scenario, catalog, case, child, paged, &mut progress).await?;
    }
    assert_eq!(
        progress.bound,
        std::collections::BTreeSet::from(["parent-a".to_owned(), "parent-b".to_owned()])
    );
    assert_eq!(progress.resumptions, if paged { 2 } else { 0 });
    let nodes = scenario.assert_nodes(case.child_kind, 2).await?;
    assert_ne!(
        nodes.first().ok_or("first version absent")?.2,
        nodes.last().ok_or("second version absent")?.2
    );
    let reader = scenario.reader().await?;
    let edges: Vec<(String, String)> = sqlx::query_as("SELECT to_kind,to_id FROM edges WHERE from_kind=$1 AND relation='VERSION_OF' ORDER BY to_id")
        .bind(case.child_kind).fetch_all(&reader).await?;
    assert_eq!(edges.len(), 2);
    assert!(edges.iter().all(|(kind, _)| kind == case.parent_kind));
    assert!(
        edges
            .iter()
            .zip(["parent-a", "parent-b"])
            .all(|((_, id), name)| id.ends_with(name))
    );
    reader.close().await;
    assert!(
        scenario
            .store
            .claim(&scenario.sweep, 1000, 10000)
            .await?
            .is_none()
    );
    scenario.finish().await
}

fn version_parent(request_name: &str, name: &str) -> Json {
    if request_name == "packageName" {
        json!({"packageName":name})
    } else if request_name == "templateName" {
        json!({"templateName":name,"templateArn":format!("arn:aws:iot:us-east-1:123456789012:provisioningtemplate/{name}")})
    } else {
        json!({"policyName":name,"policyArn":format!("arn:aws:iot:us-east-1:123456789012:policy/{name}")})
    }
}

#[derive(Default)]
struct VersionProgress {
    bound: std::collections::BTreeSet<String>,
    resumptions: usize,
}

async fn run_version_page(
    mut scenario: Scenario,
    catalog: &RuntimeCatalog<'_>,
    case: &VersionCase,
    child: &CallablePlan<'_>,
    paged: bool,
    progress: &mut VersionProgress,
) -> TestResult<Scenario> {
    let resolved_lease = scenario.claim(case.child_op).await?;
    let resumed = resolved_lease.token().is_some();
    let resolved_request = scenario.request(child, &resolved_lease)?;
    let binding = child.bindings().first().ok_or("parent binding absent")?;
    let name = path_value(resolved_request.root(), &binding.path)?
        .ok_or("actual parent request absent")?;
    let ValueRef::Text(text_name) = name else {
        return Err("parent binding is not text".into());
    };
    progress.bound.insert(text_name.to_owned());
    let body = if paged && !resumed {
        json!({case.child_items:[],"nextToken":"resume2"})
    } else {
        if resumed {
            progress.resumptions += 1;
        }
        let row = version_row(case, text_name);
        json!({case.child_items:[row]})
    };
    let wire = scenario
        .apply(
            catalog,
            child,
            resolved_lease,
            &resolved_request,
            &serde_json::to_vec(&body)?,
        )
        .await?;
    request_contains(&wire, text_name)?;
    if resumed {
        request_contains(&wire, "nextToken=resume2")?;
    }
    scenario.reopen().await
}

fn version_row(case: &VersionCase, text_name: &str) -> Json {
    if case.request_name == "packageName" {
        json!({"packageName":text_name,"versionName":"1","status":"DRAFT"})
    } else if case.request_name == "templateName" {
        json!({case.selected_name:1,"isDefaultVersion":true,"creationDate":0})
    } else {
        json!({case.selected_name:"1","isDefaultVersion":true,"createDate":0})
    }
}

#[test]
fn given_foreign_iot_summary_arns_when_actual_scope_is_checked_then_partition_account_and_region_fail_closed()
-> TestResult {
    let catalog = fixture::catalog()?;
    let plan = fixture::plan(&catalog, "iot", "ListCommands")?;
    let account = AccountId::parse("123456789012")?;
    let region = RegionId::parse("us-east-1")?;
    for arn in [
        "arn:aws:iot:us-east-1:999999999999:command/x",
        "arn:aws-cn:iot:us-east-1:123456789012:command/x",
        "arn:aws:iot:eu-west-1:123456789012:command/x",
    ] {
        let response = crate::record::policy_dfgk_tests::fixture::decode(
            &catalog,
            plan,
            &serde_json::to_vec(&json!({"commands":[{"commandArn":arn,"commandId":"x"}]}))?,
        )?;
        let rows = item_records(&response, plan.items())?;
        assert!(
            resource_id(
                rows.first().ok_or("command row absent")?,
                plan.identity(),
                Some(IdentityContext {
                    account: &account,
                    region: &region
                })
            )
            .is_err()
        );
    }
    Ok(())
}
