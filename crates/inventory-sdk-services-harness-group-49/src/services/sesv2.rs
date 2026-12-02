use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "sesv2/op_associate_email_identity_certificate.rs"]
mod op_associate_email_identity_certificate;
#[path = "sesv2/op_create_configuration_set.rs"]
mod op_create_configuration_set;
#[path = "sesv2/op_create_contact_list.rs"]
mod op_create_contact_list;
#[path = "sesv2/op_create_dedicated_ip_pool.rs"]
mod op_create_dedicated_ip_pool;
#[path = "sesv2/op_create_email_identity.rs"]
mod op_create_email_identity;
#[path = "sesv2/op_create_email_template.rs"]
mod op_create_email_template;
#[path = "sesv2/op_create_export_job.rs"]
mod op_create_export_job;
#[path = "sesv2/op_create_multi_region_endpoint.rs"]
mod op_create_multi_region_endpoint;
#[path = "sesv2/op_create_tenant.rs"]
mod op_create_tenant;
#[path = "sesv2/op_update_reputation_entity_customer_managed_status.rs"]
mod op_update_reputation_entity_customer_managed_status;

fn client(context: &Context) -> Result<aws_sdk_sesv2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_sesv2::Client>("aws_sdk_sesv2", context.max_body_bytes(), || {
        let config = aws_sdk_sesv2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_sesv2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "AssociateEmailIdentityCertificate" | "associate_email_identity_certificate" | "CreateConfigurationSet" | "create_configuration_set" | "CreateContactList" | "create_contact_list" | "CreateDedicatedIpPool" | "create_dedicated_ip_pool" | "CreateEmailIdentity" | "create_email_identity" | "CreateEmailTemplate" | "create_email_template" | "CreateExportJob" | "create_export_job" | "CreateMultiRegionEndpoint" | "create_multi_region_endpoint" | "CreateTenant" | "create_tenant" | "UpdateReputationEntityCustomerManagedStatus" | "update_reputation_entity_customer_managed_status")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AssociateEmailIdentityCertificate" | "associate_email_identity_certificate" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_associate_email_identity_certificate::invoke(context, input)); future.await }
        "CreateConfigurationSet" | "create_configuration_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_configuration_set::invoke(context, input)); future.await }
        "CreateContactList" | "create_contact_list" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_contact_list::invoke(context, input)); future.await }
        "CreateDedicatedIpPool" | "create_dedicated_ip_pool" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_dedicated_ip_pool::invoke(context, input)); future.await }
        "CreateEmailIdentity" | "create_email_identity" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_email_identity::invoke(context, input)); future.await }
        "CreateEmailTemplate" | "create_email_template" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_email_template::invoke(context, input)); future.await }
        "CreateExportJob" | "create_export_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_export_job::invoke(context, input)); future.await }
        "CreateMultiRegionEndpoint" | "create_multi_region_endpoint" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_multi_region_endpoint::invoke(context, input)); future.await }
        "CreateTenant" | "create_tenant" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_tenant::invoke(context, input)); future.await }
        "UpdateReputationEntityCustomerManagedStatus" | "update_reputation_entity_customer_managed_status" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_update_reputation_entity_customer_managed_status::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sesv2"))),
    }
}
