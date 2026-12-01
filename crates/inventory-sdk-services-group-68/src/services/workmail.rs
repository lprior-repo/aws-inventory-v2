use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeOrganization" | "describe_organization" => true,
        "ListAccessControlRules" | "list_access_control_rules" => true,
        "ListAliases" | "list_aliases" => true,
        "ListAvailabilityConfigurations" | "list_availability_configurations" => true,
        "ListGroupMembers" | "list_group_members" => true,
        "ListGroups" | "list_groups" => true,
        "ListGroupsForEntity" | "list_groups_for_entity" => true,
        "ListImpersonationRoles" | "list_impersonation_roles" => true,
        "ListMailDomains" | "list_mail_domains" => true,
        "ListMailboxPermissions" | "list_mailbox_permissions" => true,
        "ListMobileDeviceAccessOverrides" | "list_mobile_device_access_overrides" => true,
        "ListMobileDeviceAccessRules" | "list_mobile_device_access_rules" => true,
        "ListOrganizations" | "list_organizations" => true,
        "ListPersonalAccessTokens" | "list_personal_access_tokens" => true,
        "ListResourceDelegates" | "list_resource_delegates" => true,
        "ListResources" | "list_resources" => true,
        "ListUsers" | "list_users" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeOrganization" | "describe_organization" => op_describe_organization::invoke(context, input).await,
        "ListAccessControlRules" | "list_access_control_rules" => op_list_access_control_rules::invoke(context, input).await,
        "ListAliases" | "list_aliases" => op_list_aliases::invoke(context, input).await,
        "ListAvailabilityConfigurations" | "list_availability_configurations" => op_list_availability_configurations::invoke(context, input).await,
        "ListGroupMembers" | "list_group_members" => op_list_group_members::invoke(context, input).await,
        "ListGroups" | "list_groups" => op_list_groups::invoke(context, input).await,
        "ListGroupsForEntity" | "list_groups_for_entity" => op_list_groups_for_entity::invoke(context, input).await,
        "ListImpersonationRoles" | "list_impersonation_roles" => op_list_impersonation_roles::invoke(context, input).await,
        "ListMailDomains" | "list_mail_domains" => op_list_mail_domains::invoke(context, input).await,
        "ListMailboxPermissions" | "list_mailbox_permissions" => op_list_mailbox_permissions::invoke(context, input).await,
        "ListMobileDeviceAccessOverrides" | "list_mobile_device_access_overrides" => op_list_mobile_device_access_overrides::invoke(context, input).await,
        "ListMobileDeviceAccessRules" | "list_mobile_device_access_rules" => op_list_mobile_device_access_rules::invoke(context, input).await,
        "ListOrganizations" | "list_organizations" => op_list_organizations::invoke(context, input).await,
        "ListPersonalAccessTokens" | "list_personal_access_tokens" => op_list_personal_access_tokens::invoke(context, input).await,
        "ListResourceDelegates" | "list_resource_delegates" => op_list_resource_delegates::invoke(context, input).await,
        "ListResources" | "list_resources" => op_list_resources::invoke(context, input).await,
        "ListUsers" | "list_users" => op_list_users::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "workmail"))),
    }
}
