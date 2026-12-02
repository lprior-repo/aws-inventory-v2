use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "sesv2/op_get_dedicated_ips.rs"]
mod op_get_dedicated_ips;
#[path = "sesv2/op_list_configuration_sets.rs"]
mod op_list_configuration_sets;
#[path = "sesv2/op_list_contact_lists.rs"]
mod op_list_contact_lists;
#[path = "sesv2/op_list_custom_verification_email_templates.rs"]
mod op_list_custom_verification_email_templates;
#[path = "sesv2/op_list_dedicated_ip_pools.rs"]
mod op_list_dedicated_ip_pools;
#[path = "sesv2/op_list_deliverability_test_reports.rs"]
mod op_list_deliverability_test_reports;
#[path = "sesv2/op_list_email_identities.rs"]
mod op_list_email_identities;
#[path = "sesv2/op_list_email_identity_certificates.rs"]
mod op_list_email_identity_certificates;
#[path = "sesv2/op_list_email_templates.rs"]
mod op_list_email_templates;
#[path = "sesv2/op_list_export_jobs.rs"]
mod op_list_export_jobs;
#[path = "sesv2/op_list_import_jobs.rs"]
mod op_list_import_jobs;
#[path = "sesv2/op_list_multi_region_endpoints.rs"]
mod op_list_multi_region_endpoints;
#[path = "sesv2/op_list_recommendations.rs"]
mod op_list_recommendations;
#[path = "sesv2/op_list_reputation_entities.rs"]
mod op_list_reputation_entities;
#[path = "sesv2/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "sesv2/op_list_tenants.rs"]
mod op_list_tenants;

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
    matches!(operation, "GetDedicatedIps" | "get_dedicated_ips" | "ListConfigurationSets" | "list_configuration_sets" | "ListContactLists" | "list_contact_lists" | "ListCustomVerificationEmailTemplates" | "list_custom_verification_email_templates" | "ListDedicatedIpPools" | "list_dedicated_ip_pools" | "ListDeliverabilityTestReports" | "list_deliverability_test_reports" | "ListEmailIdentities" | "list_email_identities" | "ListEmailIdentityCertificates" | "list_email_identity_certificates" | "ListEmailTemplates" | "list_email_templates" | "ListExportJobs" | "list_export_jobs" | "ListImportJobs" | "list_import_jobs" | "ListMultiRegionEndpoints" | "list_multi_region_endpoints" | "ListRecommendations" | "list_recommendations" | "ListReputationEntities" | "list_reputation_entities" | "ListTagsForResource" | "list_tags_for_resource" | "ListTenants" | "list_tenants")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDedicatedIps" | "get_dedicated_ips" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_dedicated_ips::invoke(context, input)); future.await }
        "ListConfigurationSets" | "list_configuration_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configuration_sets::invoke(context, input)); future.await }
        "ListContactLists" | "list_contact_lists" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_contact_lists::invoke(context, input)); future.await }
        "ListCustomVerificationEmailTemplates" | "list_custom_verification_email_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_verification_email_templates::invoke(context, input)); future.await }
        "ListDedicatedIpPools" | "list_dedicated_ip_pools" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dedicated_ip_pools::invoke(context, input)); future.await }
        "ListDeliverabilityTestReports" | "list_deliverability_test_reports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_deliverability_test_reports::invoke(context, input)); future.await }
        "ListEmailIdentities" | "list_email_identities" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_email_identities::invoke(context, input)); future.await }
        "ListEmailIdentityCertificates" | "list_email_identity_certificates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_email_identity_certificates::invoke(context, input)); future.await }
        "ListEmailTemplates" | "list_email_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_email_templates::invoke(context, input)); future.await }
        "ListExportJobs" | "list_export_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_export_jobs::invoke(context, input)); future.await }
        "ListImportJobs" | "list_import_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_import_jobs::invoke(context, input)); future.await }
        "ListMultiRegionEndpoints" | "list_multi_region_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_multi_region_endpoints::invoke(context, input)); future.await }
        "ListRecommendations" | "list_recommendations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_recommendations::invoke(context, input)); future.await }
        "ListReputationEntities" | "list_reputation_entities" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_reputation_entities::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListTenants" | "list_tenants" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tenants::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sesv2"))),
    }
}
