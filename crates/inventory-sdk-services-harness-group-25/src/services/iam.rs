use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_add_role_to_instance_profile;
mod op_attach_role_policy;
mod op_create_access_key;
mod op_create_account_alias;
mod op_create_group;
mod op_create_instance_profile;
mod op_create_login_profile;
mod op_create_open_id_connect_provider;
mod op_create_policy;
mod op_create_policy_version;
mod op_create_role;
mod op_create_saml_provider;
mod op_create_service_specific_credential;
mod op_create_user;
mod op_put_group_policy;
mod op_put_role_policy;
mod op_put_user_policy;
mod op_tag_role;
mod op_upload_ssh_public_key;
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
    matches!(operation, "AddRoleToInstanceProfile" | "add_role_to_instance_profile" | "AttachRolePolicy" | "attach_role_policy" | "CreateAccessKey" | "create_access_key" | "CreateAccountAlias" | "create_account_alias" | "CreateGroup" | "create_group" | "CreateInstanceProfile" | "create_instance_profile" | "CreateLoginProfile" | "create_login_profile" | "CreateOpenIDConnectProvider" | "create_open_id_connect_provider" | "CreatePolicy" | "create_policy" | "CreatePolicyVersion" | "create_policy_version" | "CreateRole" | "create_role" | "CreateSAMLProvider" | "create_saml_provider" | "CreateServiceSpecificCredential" | "create_service_specific_credential" | "CreateUser" | "create_user" | "PutGroupPolicy" | "put_group_policy" | "PutRolePolicy" | "put_role_policy" | "PutUserPolicy" | "put_user_policy" | "TagRole" | "tag_role" | "UploadSSHPublicKey" | "upload_ssh_public_key" | "UploadServerCertificate" | "upload_server_certificate")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AddRoleToInstanceProfile" | "add_role_to_instance_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_add_role_to_instance_profile::invoke(context, input)); future.await }
        "AttachRolePolicy" | "attach_role_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_attach_role_policy::invoke(context, input)); future.await }
        "CreateAccessKey" | "create_access_key" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_access_key::invoke(context, input)); future.await }
        "CreateAccountAlias" | "create_account_alias" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_account_alias::invoke(context, input)); future.await }
        "CreateGroup" | "create_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_group::invoke(context, input)); future.await }
        "CreateInstanceProfile" | "create_instance_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_instance_profile::invoke(context, input)); future.await }
        "CreateLoginProfile" | "create_login_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_login_profile::invoke(context, input)); future.await }
        "CreateOpenIDConnectProvider" | "create_open_id_connect_provider" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_open_id_connect_provider::invoke(context, input)); future.await }
        "CreatePolicy" | "create_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_policy::invoke(context, input)); future.await }
        "CreatePolicyVersion" | "create_policy_version" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_policy_version::invoke(context, input)); future.await }
        "CreateRole" | "create_role" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_role::invoke(context, input)); future.await }
        "CreateSAMLProvider" | "create_saml_provider" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_saml_provider::invoke(context, input)); future.await }
        "CreateServiceSpecificCredential" | "create_service_specific_credential" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_service_specific_credential::invoke(context, input)); future.await }
        "CreateUser" | "create_user" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_user::invoke(context, input)); future.await }
        "PutGroupPolicy" | "put_group_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_group_policy::invoke(context, input)); future.await }
        "PutRolePolicy" | "put_role_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_role_policy::invoke(context, input)); future.await }
        "PutUserPolicy" | "put_user_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_user_policy::invoke(context, input)); future.await }
        "TagRole" | "tag_role" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_tag_role::invoke(context, input)); future.await }
        "UploadSSHPublicKey" | "upload_ssh_public_key" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_upload_ssh_public_key::invoke(context, input)); future.await }
        "UploadServerCertificate" | "upload_server_certificate" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_upload_server_certificate::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iam"))),
    }
}
