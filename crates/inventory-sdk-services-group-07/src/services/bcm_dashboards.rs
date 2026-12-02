use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "bcm_dashboards/op_list_dashboards.rs"]
mod op_list_dashboards;
#[path = "bcm_dashboards/op_list_scheduled_reports.rs"]
mod op_list_scheduled_reports;

fn client(context: &Context) -> Result<aws_sdk_bcmdashboards::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_bcmdashboards::Client>("aws_sdk_bcmdashboards", context.max_body_bytes(), || {
        let config = aws_sdk_bcmdashboards::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_bcmdashboards::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListDashboards" | "list_dashboards" | "ListScheduledReports" | "list_scheduled_reports")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDashboards" | "list_dashboards" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dashboards::invoke(context, input)); future.await }
        "ListScheduledReports" | "list_scheduled_reports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_scheduled_reports::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bcm-dashboards"))),
    }
}
