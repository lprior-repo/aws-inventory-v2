use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "bcm_pricing_calculator/op_list_bill_estimates.rs"]
mod op_list_bill_estimates;
#[path = "bcm_pricing_calculator/op_list_bill_scenarios.rs"]
mod op_list_bill_scenarios;
#[path = "bcm_pricing_calculator/op_list_workload_estimates.rs"]
mod op_list_workload_estimates;

fn client(context: &Context) -> Result<aws_sdk_bcmpricingcalculator::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_bcmpricingcalculator::Client>("aws_sdk_bcmpricingcalculator", context.max_body_bytes(), || {
        let config = aws_sdk_bcmpricingcalculator::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_bcmpricingcalculator::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListBillEstimates" | "list_bill_estimates" | "ListBillScenarios" | "list_bill_scenarios" | "ListWorkloadEstimates" | "list_workload_estimates")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListBillEstimates" | "list_bill_estimates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_bill_estimates::invoke(context, input)); future.await }
        "ListBillScenarios" | "list_bill_scenarios" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_bill_scenarios::invoke(context, input)); future.await }
        "ListWorkloadEstimates" | "list_workload_estimates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workload_estimates::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bcm-pricing-calculator"))),
    }
}
