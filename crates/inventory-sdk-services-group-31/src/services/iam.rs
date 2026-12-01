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
        "GetInstanceProfile" | "get_instance_profile" => op_get_instance_profile::invoke(context, input).await,
        "GetLoginProfile" | "get_login_profile" => op_get_login_profile::invoke(context, input).await,
        "GetPolicy" | "get_policy" => op_get_policy::invoke(context, input).await,
        "GetRole" | "get_role" => op_get_role::invoke(context, input).await,
        "GetUser" | "get_user" => op_get_user::invoke(context, input).await,
        "ListAccessKeys" | "list_access_keys" => op_list_access_keys::invoke(context, input).await,
        "ListAccountAliases" | "list_account_aliases" => op_list_account_aliases::invoke(context, input).await,
        "ListGroupPolicies" | "list_group_policies" => op_list_group_policies::invoke(context, input).await,
        "ListGroups" | "list_groups" => op_list_groups::invoke(context, input).await,
        "ListInstanceProfiles" | "list_instance_profiles" => op_list_instance_profiles::invoke(context, input).await,
        "ListInstanceProfilesForRole" | "list_instance_profiles_for_role" => op_list_instance_profiles_for_role::invoke(context, input).await,
        "ListMFADevices" | "list_mfa_devices" => op_list_mfa_devices::invoke(context, input).await,
        "ListOpenIDConnectProviders" | "list_open_id_connect_providers" => op_list_open_id_connect_providers::invoke(context, input).await,
        "ListPolicies" | "list_policies" => op_list_policies::invoke(context, input).await,
        "ListPolicyVersions" | "list_policy_versions" => op_list_policy_versions::invoke(context, input).await,
        "ListRolePolicies" | "list_role_policies" => op_list_role_policies::invoke(context, input).await,
        "ListRoleTags" | "list_role_tags" => op_list_role_tags::invoke(context, input).await,
        "ListRoles" | "list_roles" => op_list_roles::invoke(context, input).await,
        "ListSAMLProviders" | "list_saml_providers" => op_list_saml_providers::invoke(context, input).await,
        "ListSSHPublicKeys" | "list_ssh_public_keys" => op_list_ssh_public_keys::invoke(context, input).await,
        "ListServerCertificates" | "list_server_certificates" => op_list_server_certificates::invoke(context, input).await,
        "ListServiceSpecificCredentials" | "list_service_specific_credentials" => op_list_service_specific_credentials::invoke(context, input).await,
        "ListUserPolicies" | "list_user_policies" => op_list_user_policies::invoke(context, input).await,
        "ListUsers" | "list_users" => op_list_users::invoke(context, input).await,
        "ListVirtualMFADevices" | "list_virtual_mfa_devices" => op_list_virtual_mfa_devices::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iam"))),
    }
}
