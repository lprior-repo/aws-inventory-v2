use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "notificationscontacts/op_get_email_contact.rs"]
mod op_get_email_contact;
#[path = "notificationscontacts/op_list_email_contacts.rs"]
mod op_list_email_contacts;

fn client(context: &Context) -> Result<aws_sdk_notificationscontacts::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_notificationscontacts::Client>("aws_sdk_notificationscontacts", context.max_body_bytes(), || {
        let config = aws_sdk_notificationscontacts::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_notificationscontacts::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetEmailContact" | "get_email_contact" | "ListEmailContacts" | "list_email_contacts")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetEmailContact" | "get_email_contact" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_email_contact::invoke(context, input)); future.await }
        "ListEmailContacts" | "list_email_contacts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_email_contacts::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "notificationscontacts"))),
    }
}
