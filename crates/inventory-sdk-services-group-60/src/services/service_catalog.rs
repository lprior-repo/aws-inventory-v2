use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListConstraintsForPortfolio" | "list_constraints_for_portfolio" | "ListPortfolios" | "list_portfolios" | "ListPrincipalsForPortfolio" | "list_principals_for_portfolio" | "ListProvisionedProductPlans" | "list_provisioned_product_plans" | "ListServiceActions" | "list_service_actions" | "ListTagOptions" | "list_tag_options")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListConstraintsForPortfolio" | "list_constraints_for_portfolio" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_constraints_for_portfolio::invoke(context, input)); future.await }
        "ListPortfolios" | "list_portfolios" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_portfolios::invoke(context, input)); future.await }
        "ListPrincipalsForPortfolio" | "list_principals_for_portfolio" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_principals_for_portfolio::invoke(context, input)); future.await }
        "ListProvisionedProductPlans" | "list_provisioned_product_plans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_provisioned_product_plans::invoke(context, input)); future.await }
        "ListServiceActions" | "list_service_actions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_service_actions::invoke(context, input)); future.await }
        "ListTagOptions" | "list_tag_options" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tag_options::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "service-catalog"))),
    }
}
