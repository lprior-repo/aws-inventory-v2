use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "wellarchitected/op_create_profile.rs"]
mod op_create_profile;
#[path = "wellarchitected/op_create_review_template.rs"]
mod op_create_review_template;
#[path = "wellarchitected/op_create_workload.rs"]
mod op_create_workload;
#[path = "wellarchitected/op_import_lens.rs"]
mod op_import_lens;

fn client(context: &Context) -> Result<aws_sdk_wellarchitected::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_wellarchitected::Client>("aws_sdk_wellarchitected", context.max_body_bytes(), || {
        let config = aws_sdk_wellarchitected::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_wellarchitected::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateProfile" | "create_profile" | "CreateReviewTemplate" | "create_review_template" | "CreateWorkload" | "create_workload" | "ImportLens" | "import_lens")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateProfile" | "create_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_profile::invoke(context, input)); future.await }
        "CreateReviewTemplate" | "create_review_template" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_review_template::invoke(context, input)); future.await }
        "CreateWorkload" | "create_workload" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_workload::invoke(context, input)); future.await }
        "ImportLens" | "import_lens" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_import_lens::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "wellarchitected"))),
    }
}
