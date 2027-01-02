use super::*;
mod owned_versions;

struct RootCase {
    operation: &'static str,
    items: &'static str,
    identity: &'static str,
    prefix: &'static str,
    kind: &'static str,
    token: &'static str,
    row: Json,
}

fn roots() -> Vec<RootCase> {
    vec![
        RootCase {
            operation: "ListAuthorizers",
            items: "authorizers",
            identity: "authorizerArn",
            prefix: "authorizer",
            kind: "AWS::IoT::Authorizer",
            token: "nextMarker",
            row: json!({"authorizerName":"visible"}),
        },
        RootCase {
            operation: "ListCACertificates",
            items: "certificates",
            identity: "certificateArn",
            prefix: "cacert",
            kind: "AWS::IoT::CACertificate",
            token: "nextMarker",
            row: json!({"certificateId":"visible","status":"ACTIVE","creationDate":0}),
        },
        RootCase {
            operation: "ListCertificates",
            items: "certificates",
            identity: "certificateArn",
            prefix: "cert",
            kind: "AWS::IoT::Certificate",
            token: "nextMarker",
            row: json!({"certificateId":"visible","status":"ACTIVE","certificateMode":"DEFAULT","creationDate":0}),
        },
        RootCase {
            operation: "ListCertificateProviders",
            items: "certificateProviders",
            identity: "certificateProviderArn",
            prefix: "certificateprovider",
            kind: "AWS::IoT::CertificateProvider",
            token: "nextToken",
            row: json!({"certificateProviderName":"visible"}),
        },
        RootCase {
            operation: "ListCommands",
            items: "commands",
            identity: "commandArn",
            prefix: "command",
            kind: "AWS::IoT::Command",
            token: "nextToken",
            row: json!({"commandId":"visible","displayName":"command","createdAt":0,"lastUpdatedAt":0,"deprecated":false,"pendingDeletion":false}),
        },
        RootCase {
            operation: "ListFleetMetrics",
            items: "fleetMetrics",
            identity: "metricArn",
            prefix: "metric",
            kind: "AWS::IoT::FleetMetric",
            token: "nextToken",
            row: json!({"metricName":"visible"}),
        },
        RootCase {
            operation: "ListMitigationActions",
            items: "actionIdentifiers",
            identity: "actionArn",
            prefix: "mitigationaction",
            kind: "AWS::IoT::MitigationAction",
            token: "nextToken",
            row: json!({"actionName":"visible","creationDate":0}),
        },
        RootCase {
            operation: "ListJobTemplates",
            items: "jobTemplates",
            identity: "jobTemplateArn",
            prefix: "jobtemplate",
            kind: "AWS::IoT::JobTemplate",
            token: "nextToken",
            row: json!({"jobTemplateId":"visible","description":"metadata","createdAt":0}),
        },
        RootCase {
            operation: "ListPackages",
            items: "packageSummaries",
            identity: "packageName",
            prefix: "",
            kind: "AWS::IoT::SoftwarePackage",
            token: "nextToken",
            row: json!({"defaultVersionName":"v1","creationDate":0,"lastModifiedDate":0}),
        },
        RootCase {
            operation: "ListProvisioningTemplates",
            items: "templates",
            identity: "templateArn",
            prefix: "provisioningtemplate",
            kind: "AWS::IoT::ProvisioningTemplate",
            token: "nextToken",
            row: json!({"templateName":"visible","enabled":true,"creationDate":0}),
        },
        RootCase {
            operation: "ListScheduledAudits",
            items: "scheduledAudits",
            identity: "scheduledAuditArn",
            prefix: "scheduledaudit",
            kind: "AWS::IoT::ScheduledAudit",
            token: "nextToken",
            row: json!({"scheduledAuditName":"visible","frequency":"DAILY"}),
        },
        RootCase {
            operation: "ListStreams",
            items: "streams",
            identity: "streamArn",
            prefix: "stream",
            kind: "AWS::IoT::Stream",
            token: "nextToken",
            row: json!({"streamId":"visible","streamVersion":1,"description":"metadata"}),
        },
        RootCase {
            operation: "ListTopicRules",
            items: "rules",
            identity: "ruleArn",
            prefix: "rule",
            kind: "AWS::IoT::TopicRule",
            token: "nextToken",
            row: json!({"ruleName":"visible","topicPattern":"sensors/#","ruleDisabled":true,"createdAt":0}),
        },
        RootCase {
            operation: "ListOTAUpdates",
            items: "otaUpdates",
            identity: "otaUpdateArn",
            prefix: "otaupdate",
            kind: "AWS::IoT::OTAUpdate",
            token: "nextToken",
            row: json!({"otaUpdateId":"visible","creationDate":0}),
        },
        RootCase {
            operation: "ListJobs",
            items: "jobs",
            identity: "jobArn",
            prefix: "job",
            kind: "AWS::IoT::Job",
            token: "nextToken",
            row: json!({"jobId":"visible","status":"CANCELED","createdAt":0,"lastUpdatedAt":0}),
        },
    ]
}

async fn empty_first_page(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    mut scenario: Scenario,
    case: &RootCase,
) -> TestResult<Scenario> {
    let first = scenario.claim(case.operation).await?;
    let request = scenario.request(plan, &first)?;
    let empty = json!({(case.items):[],(case.token):"resume2"});
    scenario
        .apply(catalog, plan, first, &request, &serde_json::to_vec(&empty)?)
        .await?;
    scenario = scenario.reopen().await?;
    assert!(scenario.assert_nodes(case.kind, 0).await?.is_empty());
    Ok(scenario)
}

async fn child_version_page(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    scenario: &Scenario,
    parent_operation: &str,
) -> TestResult {
    if parent_operation != "ListPackages" && parent_operation != "ListProvisioningTemplates" {
        return Ok(());
    }
    let (operation, items) = if parent_operation == "ListPackages" {
        ("ListPackageVersions", "packageVersionSummaries")
    } else {
        ("ListProvisioningTemplateVersions", "versions")
    };
    let child = fixture::plan(catalog, "iot", operation)?;
    let lease = scenario.claim(operation).await?;
    let bound_request = scenario.request(child, &lease)?;
    scenario
        .apply(
            catalog,
            child,
            lease,
            &bound_request,
            &serde_json::to_vec(&json!({items:[]}))?,
        )
        .await?;
    Ok(())
}

async fn run_root_case(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    case: RootCase,
) -> TestResult {
    let plan = fixture::plan(catalog, "iot", case.operation)?;
    let scenario = Scenario::new(catalog, case.operation).await?;
    scenario.seed(plan).await?;
    let mut scenario = empty_first_page(catalog, plan, scenario, &case).await?;
    let second = scenario.claim(case.operation).await?;
    let resolved_request = scenario.request(plan, &second)?;
    let id = if case.identity == "packageName" {
        "visible".to_owned()
    } else {
        format!("arn:aws:iot:us-east-1:123456789012:{}/visible", case.prefix)
    };
    let mut row = case.row;
    row.as_object_mut()
        .ok_or("summary not an object")?
        .insert(case.identity.to_owned(), json!(id));
    let wire = scenario
        .apply(
            catalog,
            plan,
            second,
            &resolved_request,
            &serde_json::to_vec(&json!({(case.items):[row]}))?,
        )
        .await?;
    request_contains(
        &wire,
        if case.token == "nextMarker" {
            "marker=resume2"
        } else {
            "nextToken=resume2"
        },
    )?;
    let nodes = scenario.assert_nodes(case.kind, 1).await?;
    assert_eq!(nodes.first().ok_or("page-two root absent")?.2, id);
    assert_eq!(nodes.first().ok_or("page-two root absent")?.1, "us-east-1");
    child_version_page(catalog, &scenario, case.operation).await?;
    assert!(
        scenario
            .store
            .claim(&scenario.sweep, 1000, 10000)
            .await?
            .is_none(),
        "unreviewed extra work remained"
    );
    scenario.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_empty_iot_first_pages_when_real_cursors_resume_then_every_safe_root_is_durable_and_projectable()
-> TestResult {
    let catalog = fixture::catalog()?;
    for case in roots() {
        run_root_case(&catalog, case).await?;
    }
    Ok(())
}
