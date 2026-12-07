use super::*;

#[tokio::test]
async fn given_public_and_owned_sagemaker_hubs_when_pages_execute_then_only_owned_hubs_are_stored()
-> TestResult {
    let catalog = fixture::catalog()?;
    let scenario = Scenario::new(&catalog, "sagemaker-owned-hubs", "us-east-1").await?;
    let plan = fixture::plan(&catalog, "sagemaker", "ListHubs")?;
    scenario.seed(plan).await?;
    let owned = "arn:aws:sagemaker:us-east-1:123456789012:hub/SageMakerPublicHub";
    let public = "arn:aws:sagemaker:us-east-1:aws:hub/SageMakerPublicHub";
    scenario
        .run(&catalog, 2, |_, lease, wire| {
            let second = lease.token().is_some();
            assert_eq!(
                body(wire)?.get("NextToken").and_then(Json::as_str),
                second.then_some("page-two")
            );
            let arn = if second { owned } else { public };
            paginated(
                json!({"HubSummaries":[{
                    "CreationTime": 0,
                    "HubArn": arn,
                    "HubName": "SageMakerPublicHub",
                    "HubStatus": "InService",
                    "LastModifiedTime": 0
                }]}),
                "NextToken",
                second,
            )
        })
        .await?;
    assert_eq!(
        scenario.saved().await?,
        vec![(
            plan.kind().as_str().to_owned(),
            owned.to_owned(),
            "us-east-1".to_owned()
        )]
    );
    Ok(())
}

#[tokio::test]
async fn given_a_public_sagemaker_hub_in_the_wrong_region_when_listed_then_the_page_still_fails()
-> TestResult {
    let catalog = fixture::catalog()?;
    let scenario = Scenario::new(&catalog, "sagemaker-wrong-hub-region", "us-east-1").await?;
    let plan = fixture::plan(&catalog, "sagemaker", "ListHubs")?;
    scenario.seed(plan).await?;
    let error = scenario
        .step(&catalog, &mut |_, _, _| {
            bytes(json!({"HubSummaries":[{
                "HubArn": "arn:aws:sagemaker:us-west-2:aws:hub/SageMakerPublicHub",
                "HubName": "SageMakerPublicHub"
            }]}))
        })
        .await
        .err()
        .ok_or("accepted a public hub outside the requested region")?;
    assert!(matches!(
        error.downcast_ref::<SweepError>(),
        Some(SweepError::Operation("modeled ARN is malformed"))
    ));
    assert!(scenario.saved().await?.is_empty());
    Ok(())
}
