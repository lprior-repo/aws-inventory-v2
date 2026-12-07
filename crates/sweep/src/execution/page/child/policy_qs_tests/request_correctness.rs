use super::*;

#[tokio::test]
async fn given_ses_endpoints_in_a_primary_region_when_pages_resume_then_both_calls_use_the_service_limit()
-> TestResult {
    let catalog = fixture::catalog()?;
    let plan = fixture::plan(&catalog, "sesv2", "ListMultiRegionEndpoints")?;
    let scenario = Scenario::new(&catalog, "ses-multi-region-page-size", "us-west-2").await?;
    scenario.seed(plan).await?;
    scenario
        .run(&catalog, 2, |_, lease, wire| {
            assert_eq!(wire.uri().path(), "/v2/email/multi-region-endpoints");
            let query = wire.uri().query().ok_or("SES request missing query")?;
            let second = lease.token().is_some();
            assert!(query.split('&').any(|pair| pair == "PageSize=100"));
            assert_eq!(
                query.split('&').find(|pair| pair.starts_with("NextToken=")),
                second.then_some("NextToken=page-two")
            );
            let id = if second { "endpoint-b" } else { "endpoint-a" };
            paginated(
                json!({"MultiRegionEndpoints":[{"EndpointId":id,"EndpointName":id}]}),
                "NextToken",
                second,
            )
        })
        .await?;
    assert_eq!(count(&scenario.saved().await?, plan.kind().as_str()), 2);
    Ok(())
}

#[test]
fn given_a_non_virginia_home_when_notifications_are_planned_then_all_metadata_uses_the_virginia_control_plane()
-> TestResult {
    let catalog = fixture::catalog()?;
    let home = RegionId::parse("eu-west-1")?;
    for operation in [
        "ListNotificationConfigurations",
        "ListManagedNotificationConfigurations",
        "ListNotificationHubs",
        "ListEventRules",
        "ListManagedNotificationChannelAssociations",
    ] {
        let plan = fixture::plan(&catalog, "notifications", operation)?;
        assert_eq!(plan.scope(), PlanScope::Account, "{operation}");
        let request = routing::request_region(plan, &Region::Global, &home, None)?;
        let endpoint = routing::resolve(plan, &request)?;
        assert_eq!(endpoint.url, "https://notifications.us-east-1.api.aws");
        assert_eq!(endpoint.signing_region, "us-east-1");
    }
    Ok(())
}

#[tokio::test]
async fn given_default_and_owned_catalog_rows_when_collected_then_only_account_owned_resources_persist()
-> TestResult {
    let catalog = fixture::catalog()?;
    let scenario = Scenario::new(&catalog, "provider-owned-catalog-rows", "us-east-1").await?;
    let billing = fixture::plan(&catalog, "billingconductor", "ListPricingPlans")?;
    let guardduty = fixture::plan(&catalog, "guardduty", "ListCustomDetectionRules")?;
    scenario.seed(billing).await?;
    scenario.seed(guardduty).await?;
    let plan_arn = "arn:aws:billingconductor::123456789012:pricingplan/owned";
    let rule_arn = "arn:aws:guardduty:us-east-1:123456789012:detection-rule/custom/owned";
    scenario
        .run(&catalog, 2, |plan, _, _| match plan.service_name() {
            "billingconductor" => bytes(json!({"PricingPlans":[
                {"Arn":"arn:aws:billingconductor::aws:pricingplan/BasicPricingPlan"},
                {"Arn":plan_arn}
            ]})),
            "guardduty" => bytes(json!({"Rules":[
                {"Arn":"arn:aws:guardduty::aws:detection-rule/custom/example","RuleId":"example"},
                {"Arn":rule_arn,"RuleId":"owned"}
            ]})),
            other => Err(format!("unexpected service {other}").into()),
        })
        .await?;
    let saved = scenario.saved().await?;
    assert!(saved.iter().any(|(_, key, _)| key == plan_arn), "{saved:?}");
    assert!(saved.iter().any(|(_, key, _)| key == rule_arn), "{saved:?}");
    assert_eq!(saved.len(), 2);
    Ok(())
}
