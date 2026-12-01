use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListApplications" | "list_applications" => true,
        "ListAttributeGroups" | "list_attribute_groups" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListApplications" | "list_applications" => op_list_applications::invoke(context, input).await,
        "ListAttributeGroups" | "list_attribute_groups" => op_list_attribute_groups::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "service-catalog-appregistry"))),
    }
}
