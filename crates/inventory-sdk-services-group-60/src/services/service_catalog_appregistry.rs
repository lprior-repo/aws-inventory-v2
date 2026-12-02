use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "service_catalog_appregistry/op_list_applications.rs"]
mod op_list_applications;
#[path = "service_catalog_appregistry/op_list_attribute_groups.rs"]
mod op_list_attribute_groups;
#[path = "service_catalog_appregistry/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_servicecatalogappregistry::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_servicecatalogappregistry::Client>("aws_sdk_servicecatalogappregistry", context.max_body_bytes(), || {
        let config = aws_sdk_servicecatalogappregistry::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_servicecatalogappregistry::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListApplications" | "list_applications" | "ListAttributeGroups" | "list_attribute_groups" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListApplications" | "list_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_applications::invoke(context, input)); future.await }
        "ListAttributeGroups" | "list_attribute_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_attribute_groups::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "service-catalog-appregistry"))),
    }
}
