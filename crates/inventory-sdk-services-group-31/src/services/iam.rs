use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "iam/op_get_instance_profile.rs"]
mod op_get_instance_profile;
#[path = "iam/op_get_login_profile.rs"]
mod op_get_login_profile;
#[path = "iam/op_get_policy.rs"]
mod op_get_policy;
#[path = "iam/op_get_role.rs"]
mod op_get_role;
#[path = "iam/op_get_user.rs"]
mod op_get_user;
#[path = "iam/op_list_access_keys.rs"]
mod op_list_access_keys;
#[path = "iam/op_list_account_aliases.rs"]
mod op_list_account_aliases;
#[path = "iam/op_list_group_policies.rs"]
mod op_list_group_policies;
#[path = "iam/op_list_groups.rs"]
mod op_list_groups;
#[path = "iam/op_list_instance_profiles.rs"]
mod op_list_instance_profiles;
#[path = "iam/op_list_instance_profiles_for_role.rs"]
mod op_list_instance_profiles_for_role;
#[path = "iam/op_list_mfa_devices.rs"]
mod op_list_mfa_devices;
#[path = "iam/op_list_open_id_connect_providers.rs"]
mod op_list_open_id_connect_providers;
#[path = "iam/op_list_policies.rs"]
mod op_list_policies;
#[path = "iam/op_list_policy_versions.rs"]
mod op_list_policy_versions;
#[path = "iam/op_list_role_policies.rs"]
mod op_list_role_policies;
#[path = "iam/op_list_role_tags.rs"]
mod op_list_role_tags;
#[path = "iam/op_list_roles.rs"]
mod op_list_roles;
#[path = "iam/op_list_saml_providers.rs"]
mod op_list_saml_providers;
#[path = "iam/op_list_ssh_public_keys.rs"]
mod op_list_ssh_public_keys;
#[path = "iam/op_list_server_certificates.rs"]
mod op_list_server_certificates;
#[path = "iam/op_list_service_specific_credentials.rs"]
mod op_list_service_specific_credentials;
#[path = "iam/op_list_user_policies.rs"]
mod op_list_user_policies;
#[path = "iam/op_list_users.rs"]
mod op_list_users;
#[path = "iam/op_list_virtual_mfa_devices.rs"]
mod op_list_virtual_mfa_devices;

fn client(context: &Context) -> Result<aws_sdk_iam::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_iam::Client>("aws_sdk_iam", context.max_body_bytes(), || {
        let config = aws_sdk_iam::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_iam::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetInstanceProfile" | "get_instance_profile" | "GetLoginProfile" | "get_login_profile" | "GetPolicy" | "get_policy" | "GetRole" | "get_role" | "GetUser" | "get_user" | "ListAccessKeys" | "list_access_keys" | "ListAccountAliases" | "list_account_aliases" | "ListGroupPolicies" | "list_group_policies" | "ListGroups" | "list_groups" | "ListInstanceProfiles" | "list_instance_profiles" | "ListInstanceProfilesForRole" | "list_instance_profiles_for_role" | "ListMFADevices" | "list_mfa_devices" | "ListOpenIDConnectProviders" | "list_open_id_connect_providers" | "ListPolicies" | "list_policies" | "ListPolicyVersions" | "list_policy_versions" | "ListRolePolicies" | "list_role_policies" | "ListRoleTags" | "list_role_tags" | "ListRoles" | "list_roles" | "ListSAMLProviders" | "list_saml_providers" | "ListSSHPublicKeys" | "list_ssh_public_keys" | "ListServerCertificates" | "list_server_certificates" | "ListServiceSpecificCredentials" | "list_service_specific_credentials" | "ListUserPolicies" | "list_user_policies" | "ListUsers" | "list_users" | "ListVirtualMFADevices" | "list_virtual_mfa_devices")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetInstanceProfile" | "get_instance_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_instance_profile::invoke(context, input)); future.await }
        "GetLoginProfile" | "get_login_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_login_profile::invoke(context, input)); future.await }
        "GetPolicy" | "get_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_policy::invoke(context, input)); future.await }
        "GetRole" | "get_role" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_role::invoke(context, input)); future.await }
        "GetUser" | "get_user" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_user::invoke(context, input)); future.await }
        "ListAccessKeys" | "list_access_keys" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_keys::invoke(context, input)); future.await }
        "ListAccountAliases" | "list_account_aliases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_account_aliases::invoke(context, input)); future.await }
        "ListGroupPolicies" | "list_group_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_group_policies::invoke(context, input)); future.await }
        "ListGroups" | "list_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_groups::invoke(context, input)); future.await }
        "ListInstanceProfiles" | "list_instance_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_instance_profiles::invoke(context, input)); future.await }
        "ListInstanceProfilesForRole" | "list_instance_profiles_for_role" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_instance_profiles_for_role::invoke(context, input)); future.await }
        "ListMFADevices" | "list_mfa_devices" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_mfa_devices::invoke(context, input)); future.await }
        "ListOpenIDConnectProviders" | "list_open_id_connect_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_open_id_connect_providers::invoke(context, input)); future.await }
        "ListPolicies" | "list_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_policies::invoke(context, input)); future.await }
        "ListPolicyVersions" | "list_policy_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_policy_versions::invoke(context, input)); future.await }
        "ListRolePolicies" | "list_role_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_role_policies::invoke(context, input)); future.await }
        "ListRoleTags" | "list_role_tags" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_role_tags::invoke(context, input)); future.await }
        "ListRoles" | "list_roles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_roles::invoke(context, input)); future.await }
        "ListSAMLProviders" | "list_saml_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_saml_providers::invoke(context, input)); future.await }
        "ListSSHPublicKeys" | "list_ssh_public_keys" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ssh_public_keys::invoke(context, input)); future.await }
        "ListServerCertificates" | "list_server_certificates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_server_certificates::invoke(context, input)); future.await }
        "ListServiceSpecificCredentials" | "list_service_specific_credentials" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_service_specific_credentials::invoke(context, input)); future.await }
        "ListUserPolicies" | "list_user_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_user_policies::invoke(context, input)); future.await }
        "ListUsers" | "list_users" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_users::invoke(context, input)); future.await }
        "ListVirtualMFADevices" | "list_virtual_mfa_devices" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_virtual_mfa_devices::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iam"))),
    }
}
