use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "service_catalog/op_list_constraints_for_portfolio.rs"]
mod op_list_constraints_for_portfolio;
#[path = "service_catalog/op_list_portfolios.rs"]
mod op_list_portfolios;
#[path = "service_catalog/op_list_principals_for_portfolio.rs"]
mod op_list_principals_for_portfolio;
#[path = "service_catalog/op_list_provisioned_product_plans.rs"]
mod op_list_provisioned_product_plans;
#[path = "service_catalog/op_list_service_actions.rs"]
mod op_list_service_actions;
#[path = "service_catalog/op_list_tag_options.rs"]
mod op_list_tag_options;

fn client(context: &Context) -> Result<aws_sdk_servicecatalog::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_servicecatalog::Client>("aws_sdk_servicecatalog", context.max_body_bytes(), || {
        let config = aws_sdk_servicecatalog::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_servicecatalog::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListConstraintsForPortfolio" | "list_constraints_for_portfolio" => true,
        "ListPortfolios" | "list_portfolios" => true,
        "ListPrincipalsForPortfolio" | "list_principals_for_portfolio" => true,
        "ListProvisionedProductPlans" | "list_provisioned_product_plans" => true,
        "ListServiceActions" | "list_service_actions" => true,
        "ListTagOptions" | "list_tag_options" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListConstraintsForPortfolio" | "list_constraints_for_portfolio" => op_list_constraints_for_portfolio::invoke(context, input).await,
        "ListPortfolios" | "list_portfolios" => op_list_portfolios::invoke(context, input).await,
        "ListPrincipalsForPortfolio" | "list_principals_for_portfolio" => op_list_principals_for_portfolio::invoke(context, input).await,
        "ListProvisionedProductPlans" | "list_provisioned_product_plans" => op_list_provisioned_product_plans::invoke(context, input).await,
        "ListServiceActions" | "list_service_actions" => op_list_service_actions::invoke(context, input).await,
        "ListTagOptions" | "list_tag_options" => op_list_tag_options::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "service-catalog"))),
    }
}
