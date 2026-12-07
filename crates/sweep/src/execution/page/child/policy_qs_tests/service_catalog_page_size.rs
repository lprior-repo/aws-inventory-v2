use super::*;

#[tokio::test]
async fn given_service_catalog_portfolios_when_pages_execute_then_first_and_continuation_requests_send_the_service_maximum_page_size()
-> TestResult {
    let catalog = fixture::catalog()?;
    let scenario = Scenario::new(
        &catalog,
        "service-catalog-list-portfolios-page-size",
        "us-east-1",
    )
    .await?;
    scenario
        .seed(fixture::plan(
            &catalog,
            "service-catalog",
            "ListPortfolios",
        )?)
        .await?;
    scenario
        .run(&catalog, 6, |plan, lease, wire| {
            match plan.operation_name() {
                "ListPrincipalsForPortfolio" => return bytes(json!({"Principals": []})),
                "ListConstraintsForPortfolio" => return bytes(json!({"ConstraintDetails": []})),
                "ListPortfolios" => {}
                other => return Err(format!("unexpected operation {other}").into()),
            }
            let request = body(wire)?;
            assert_eq!(request["PageSize"], json!(20));
            let second = lease.token().is_some();
            assert_eq!(
                request.get("PageToken").and_then(Json::as_str),
                second.then_some("page-two")
            );
            let id = if second { "port-2" } else { "port-1" };
            paginated(
                json!({"PortfolioDetails":[{
                    "Id": id,
                    "ARN": format!("arn:aws:catalog:us-east-1:123456789012:portfolio/{id}"),
                    "DisplayName": id,
                    "ProviderName": "p"
                }]}),
                "NextPageToken",
                second,
            )
        })
        .await?;
    assert_eq!(
        count(&scenario.saved().await?, "AWS::ServiceCatalog::Portfolio"),
        2
    );
    Ok(())
}
