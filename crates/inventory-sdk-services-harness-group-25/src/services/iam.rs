use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "iam/op_add_role_to_instance_profile.rs"]
mod op_add_role_to_instance_profile;
#[path = "iam/op_attach_role_policy.rs"]
mod op_attach_role_policy;
#[path = "iam/op_create_access_key.rs"]
mod op_create_access_key;
#[path = "iam/op_create_account_alias.rs"]
mod op_create_account_alias;
#[path = "iam/op_create_group.rs"]
mod op_create_group;
#[path = "iam/op_create_instance_profile.rs"]
mod op_create_instance_profile;
#[path = "iam/op_create_login_profile.rs"]
mod op_create_login_profile;
#[path = "iam/op_create_open_id_connect_provider.rs"]
mod op_create_open_id_connect_provider;
#[path = "iam/op_create_policy.rs"]
mod op_create_policy;
#[path = "iam/op_create_policy_version.rs"]
mod op_create_policy_version;
#[path = "iam/op_create_role.rs"]
mod op_create_role;
#[path = "iam/op_create_saml_provider.rs"]
mod op_create_saml_provider;
#[path = "iam/op_create_service_specific_credential.rs"]
mod op_create_service_specific_credential;
#[path = "iam/op_create_user.rs"]
mod op_create_user;
#[path = "iam/op_put_group_policy.rs"]
mod op_put_group_policy;
#[path = "iam/op_put_role_policy.rs"]
mod op_put_role_policy;
#[path = "iam/op_put_user_policy.rs"]
mod op_put_user_policy;
#[path = "iam/op_tag_role.rs"]
mod op_tag_role;
#[path = "iam/op_upload_ssh_public_key.rs"]
mod op_upload_ssh_public_key;
#[path = "iam/op_upload_server_certificate.rs"]
mod op_upload_server_certificate;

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
    match operation {
        "AddRoleToInstanceProfile" | "add_role_to_instance_profile" => true,
        "AttachRolePolicy" | "attach_role_policy" => true,
        "CreateAccessKey" | "create_access_key" => true,
        "CreateAccountAlias" | "create_account_alias" => true,
        "CreateGroup" | "create_group" => true,
        "CreateInstanceProfile" | "create_instance_profile" => true,
        "CreateLoginProfile" | "create_login_profile" => true,
        "CreateOpenIDConnectProvider" | "create_open_id_connect_provider" => true,
        "CreatePolicy" | "create_policy" => true,
        "CreatePolicyVersion" | "create_policy_version" => true,
        "CreateRole" | "create_role" => true,
        "CreateSAMLProvider" | "create_saml_provider" => true,
        "CreateServiceSpecificCredential" | "create_service_specific_credential" => true,
        "CreateUser" | "create_user" => true,
        "PutGroupPolicy" | "put_group_policy" => true,
        "PutRolePolicy" | "put_role_policy" => true,
        "PutUserPolicy" | "put_user_policy" => true,
        "TagRole" | "tag_role" => true,
        "UploadSSHPublicKey" | "upload_ssh_public_key" => true,
        "UploadServerCertificate" | "upload_server_certificate" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AddRoleToInstanceProfile" | "add_role_to_instance_profile" => op_add_role_to_instance_profile::invoke(context, input).await,
        "AttachRolePolicy" | "attach_role_policy" => op_attach_role_policy::invoke(context, input).await,
        "CreateAccessKey" | "create_access_key" => op_create_access_key::invoke(context, input).await,
        "CreateAccountAlias" | "create_account_alias" => op_create_account_alias::invoke(context, input).await,
        "CreateGroup" | "create_group" => op_create_group::invoke(context, input).await,
        "CreateInstanceProfile" | "create_instance_profile" => op_create_instance_profile::invoke(context, input).await,
        "CreateLoginProfile" | "create_login_profile" => op_create_login_profile::invoke(context, input).await,
        "CreateOpenIDConnectProvider" | "create_open_id_connect_provider" => op_create_open_id_connect_provider::invoke(context, input).await,
        "CreatePolicy" | "create_policy" => op_create_policy::invoke(context, input).await,
        "CreatePolicyVersion" | "create_policy_version" => op_create_policy_version::invoke(context, input).await,
        "CreateRole" | "create_role" => op_create_role::invoke(context, input).await,
        "CreateSAMLProvider" | "create_saml_provider" => op_create_saml_provider::invoke(context, input).await,
        "CreateServiceSpecificCredential" | "create_service_specific_credential" => op_create_service_specific_credential::invoke(context, input).await,
        "CreateUser" | "create_user" => op_create_user::invoke(context, input).await,
        "PutGroupPolicy" | "put_group_policy" => op_put_group_policy::invoke(context, input).await,
        "PutRolePolicy" | "put_role_policy" => op_put_role_policy::invoke(context, input).await,
        "PutUserPolicy" | "put_user_policy" => op_put_user_policy::invoke(context, input).await,
        "TagRole" | "tag_role" => op_tag_role::invoke(context, input).await,
        "UploadSSHPublicKey" | "upload_ssh_public_key" => op_upload_ssh_public_key::invoke(context, input).await,
        "UploadServerCertificate" | "upload_server_certificate" => op_upload_server_certificate::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iam"))),
    }
}
