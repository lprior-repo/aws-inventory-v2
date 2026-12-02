use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "ssm_incidents/op_list_incident_records.rs"]
mod op_list_incident_records;
#[path = "ssm_incidents/op_list_replication_sets.rs"]
mod op_list_replication_sets;
#[path = "ssm_incidents/op_list_response_plans.rs"]
mod op_list_response_plans;
#[path = "ssm_incidents/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_ssmincidents::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ssmincidents::Client>("aws_sdk_ssmincidents", context.max_body_bytes(), || {
        let config = aws_sdk_ssmincidents::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ssmincidents::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListIncidentRecords" | "list_incident_records" | "ListReplicationSets" | "list_replication_sets" | "ListResponsePlans" | "list_response_plans" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListIncidentRecords" | "list_incident_records" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_incident_records::invoke(context, input)); future.await }
        "ListReplicationSets" | "list_replication_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_replication_sets::invoke(context, input)); future.await }
        "ListResponsePlans" | "list_response_plans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_response_plans::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ssm-incidents"))),
    }
}
