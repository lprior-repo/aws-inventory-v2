use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "socialmessaging/op_list_linked_whats_app_business_accounts.rs"]
mod op_list_linked_whats_app_business_accounts;
#[path = "socialmessaging/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_socialmessaging::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_socialmessaging::Client>("aws_sdk_socialmessaging", context.max_body_bytes(), || {
        let config = aws_sdk_socialmessaging::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_socialmessaging::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListLinkedWhatsAppBusinessAccounts" | "list_linked_whats_app_business_accounts" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListLinkedWhatsAppBusinessAccounts" | "list_linked_whats_app_business_accounts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_linked_whats_app_business_accounts::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "socialmessaging"))),
    }
}
