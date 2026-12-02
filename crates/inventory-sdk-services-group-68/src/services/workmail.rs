use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "workmail/op_describe_organization.rs"]
mod op_describe_organization;
#[path = "workmail/op_list_access_control_rules.rs"]
mod op_list_access_control_rules;
#[path = "workmail/op_list_aliases.rs"]
mod op_list_aliases;
#[path = "workmail/op_list_availability_configurations.rs"]
mod op_list_availability_configurations;
#[path = "workmail/op_list_group_members.rs"]
mod op_list_group_members;
#[path = "workmail/op_list_groups.rs"]
mod op_list_groups;
#[path = "workmail/op_list_groups_for_entity.rs"]
mod op_list_groups_for_entity;
#[path = "workmail/op_list_impersonation_roles.rs"]
mod op_list_impersonation_roles;
#[path = "workmail/op_list_mail_domains.rs"]
mod op_list_mail_domains;
#[path = "workmail/op_list_mailbox_permissions.rs"]
mod op_list_mailbox_permissions;
#[path = "workmail/op_list_mobile_device_access_overrides.rs"]
mod op_list_mobile_device_access_overrides;
#[path = "workmail/op_list_mobile_device_access_rules.rs"]
mod op_list_mobile_device_access_rules;
#[path = "workmail/op_list_organizations.rs"]
mod op_list_organizations;
#[path = "workmail/op_list_personal_access_tokens.rs"]
mod op_list_personal_access_tokens;
#[path = "workmail/op_list_resource_delegates.rs"]
mod op_list_resource_delegates;
#[path = "workmail/op_list_resources.rs"]
mod op_list_resources;
#[path = "workmail/op_list_users.rs"]
mod op_list_users;

fn client(context: &Context) -> Result<aws_sdk_workmail::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_workmail::Client>("aws_sdk_workmail", context.max_body_bytes(), || {
        let config = aws_sdk_workmail::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_workmail::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeOrganization" | "describe_organization" | "ListAccessControlRules" | "list_access_control_rules" | "ListAliases" | "list_aliases" | "ListAvailabilityConfigurations" | "list_availability_configurations" | "ListGroupMembers" | "list_group_members" | "ListGroups" | "list_groups" | "ListGroupsForEntity" | "list_groups_for_entity" | "ListImpersonationRoles" | "list_impersonation_roles" | "ListMailDomains" | "list_mail_domains" | "ListMailboxPermissions" | "list_mailbox_permissions" | "ListMobileDeviceAccessOverrides" | "list_mobile_device_access_overrides" | "ListMobileDeviceAccessRules" | "list_mobile_device_access_rules" | "ListOrganizations" | "list_organizations" | "ListPersonalAccessTokens" | "list_personal_access_tokens" | "ListResourceDelegates" | "list_resource_delegates" | "ListResources" | "list_resources" | "ListUsers" | "list_users")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeOrganization" | "describe_organization" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_organization::invoke(context, input)); future.await }
        "ListAccessControlRules" | "list_access_control_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_control_rules::invoke(context, input)); future.await }
        "ListAliases" | "list_aliases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_aliases::invoke(context, input)); future.await }
        "ListAvailabilityConfigurations" | "list_availability_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_availability_configurations::invoke(context, input)); future.await }
        "ListGroupMembers" | "list_group_members" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_group_members::invoke(context, input)); future.await }
        "ListGroups" | "list_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_groups::invoke(context, input)); future.await }
        "ListGroupsForEntity" | "list_groups_for_entity" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_groups_for_entity::invoke(context, input)); future.await }
        "ListImpersonationRoles" | "list_impersonation_roles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_impersonation_roles::invoke(context, input)); future.await }
        "ListMailDomains" | "list_mail_domains" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_mail_domains::invoke(context, input)); future.await }
        "ListMailboxPermissions" | "list_mailbox_permissions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_mailbox_permissions::invoke(context, input)); future.await }
        "ListMobileDeviceAccessOverrides" | "list_mobile_device_access_overrides" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_mobile_device_access_overrides::invoke(context, input)); future.await }
        "ListMobileDeviceAccessRules" | "list_mobile_device_access_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_mobile_device_access_rules::invoke(context, input)); future.await }
        "ListOrganizations" | "list_organizations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_organizations::invoke(context, input)); future.await }
        "ListPersonalAccessTokens" | "list_personal_access_tokens" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_personal_access_tokens::invoke(context, input)); future.await }
        "ListResourceDelegates" | "list_resource_delegates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_delegates::invoke(context, input)); future.await }
        "ListResources" | "list_resources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resources::invoke(context, input)); future.await }
        "ListUsers" | "list_users" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_users::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "workmail"))),
    }
}
