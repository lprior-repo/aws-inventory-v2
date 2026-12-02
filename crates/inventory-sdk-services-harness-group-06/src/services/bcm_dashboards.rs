use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "bcm_dashboards/op_create_dashboard.rs"]
mod op_create_dashboard;
#[path = "bcm_dashboards/op_create_scheduled_report.rs"]
mod op_create_scheduled_report;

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
    matches!(operation, "CreateDashboard" | "create_dashboard" | "CreateScheduledReport" | "create_scheduled_report")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDashboard" | "create_dashboard" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_dashboard::invoke(context, input)); future.await }
        "CreateScheduledReport" | "create_scheduled_report" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_scheduled_report::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bcm-dashboards"))),
    }
}
