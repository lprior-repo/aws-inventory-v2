use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "service_quotas/op_list_requested_service_quota_change_history.rs"]
mod op_list_requested_service_quota_change_history;

fn client(context: &Context) -> Result<aws_sdk_servicequotas::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_servicequotas::Client>("aws_sdk_servicequotas", context.max_body_bytes(), || {
        let config = aws_sdk_servicequotas::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_servicequotas::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListRequestedServiceQuotaChangeHistory" | "list_requested_service_quota_change_history")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListRequestedServiceQuotaChangeHistory" | "list_requested_service_quota_change_history" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_requested_service_quota_change_history::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "service-quotas"))),
    }
}
