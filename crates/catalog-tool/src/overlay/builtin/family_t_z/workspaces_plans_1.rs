use super::{inventory, path, paths, token};
use crate::overlay::{Binding, FixedValue, Identity, NameError, OperationOverlay, Scope};

pub(super) fn describe_applications() -> Result<OperationOverlay, NameError> {
    let mut operation = keyed_listing(
        "Applications",
        "ApplicationId",
        &[
            "ApplicationId",
            "Description",
            "LicenseType",
            "Name",
            "Owner",
            "State",
        ],
    )?;
    operation.page_size = Some(25);
    operation.bind.insert(path("Owner")?, Binding::Account);
    Ok(operation)
}

pub(super) fn describe_connection_aliases() -> Result<OperationOverlay, NameError> {
    keyed_listing(
        "ConnectionAliases",
        "AliasId",
        &["ConnectionString", "AliasId", "State", "OwnerAccountId"],
    )
}

pub(super) fn describe_ip_groups() -> Result<OperationOverlay, NameError> {
    keyed_listing("Result", "groupId", &["groupId", "groupName", "groupDesc"])
}

pub(super) fn describe_workspace_bundles() -> Result<OperationOverlay, NameError> {
    keyed_listing(
        "Bundles",
        "BundleId",
        &[
            "BundleId",
            "Name",
            "Owner",
            "Description",
            "ImageId",
            "State",
            "BundleType",
        ],
    )
}

pub(super) fn describe_workspace_directories() -> Result<OperationOverlay, NameError> {
    keyed_listing(
        "Directories",
        "DirectoryId",
        &[
            "DirectoryId",
            "Alias",
            "DirectoryName",
            "RegistrationCode",
            "CustomerUserName",
            "IamRoleId",
            "DirectoryType",
            "WorkspaceSecurityGroupId",
            "State",
            "Tenancy",
            "EndpointEncryptionMode",
            "WorkspaceDirectoryName",
            "WorkspaceDirectoryDescription",
            "UserIdentityType",
            "WorkspaceType",
            "ErrorMessage",
        ],
    )
}

pub(super) fn describe_workspace_images() -> Result<OperationOverlay, NameError> {
    let mut operation = keyed_listing(
        "Images",
        "ImageId",
        &[
            "ImageId",
            "Name",
            "Description",
            "State",
            "RequiredTenancy",
            "ErrorCode",
            "ErrorMessage",
            "OwnerAccountId",
        ],
    )?;
    operation
        .fixed
        .insert(path("ImageType")?, FixedValue::String("OWNED".to_owned()));
    Ok(operation)
}

pub(super) fn describe_workspaces() -> Result<OperationOverlay, NameError> {
    let mut operation = keyed_listing(
        "Workspaces",
        "WorkspaceId",
        &[
            "WorkspaceId",
            "DirectoryId",
            "UserName",
            "IpAddress",
            "Ipv6Address",
            "State",
            "BundleId",
            "SubnetId",
            "ErrorMessage",
            "ErrorCode",
            "ComputerName",
            "VolumeEncryptionKey",
            "UserVolumeEncryptionEnabled",
            "RootVolumeEncryptionEnabled",
            "WorkspaceName",
        ],
    )?;
    operation.page_size = Some(25);
    Ok(operation)
}

pub(super) fn describe_workspaces_pools() -> Result<OperationOverlay, NameError> {
    let mut operation = inventory(
        "WorkspacesPools",
        Identity::Arn(path("PoolArn")?),
        token("NextToken", "NextToken")?,
        Scope::Region,
    )?;
    operation.queryable = paths(&[
        "PoolId",
        "PoolArn",
        "PoolName",
        "Description",
        "State",
        "BundleId",
        "DirectoryId",
        "RunningMode",
    ])?;
    Ok(operation)
}

pub(super) fn list_account_links() -> Result<OperationOverlay, NameError> {
    let mut operation = keyed_listing(
        "AccountLinks",
        "AccountLinkId",
        &[
            "AccountLinkId",
            "AccountLinkStatus",
            "SourceAccountId",
            "TargetAccountId",
        ],
    )?;
    operation.page_size = Some(25);
    Ok(operation)
}

pub(super) fn list_account_models() -> Result<OperationOverlay, NameError> {
    keyed_listing("Models", "ModelId", &["ModelId", "Name", "Status"])
}

pub(super) fn list_agentic_connectors() -> Result<OperationOverlay, NameError> {
    keyed_listing(
        "AgenticConnectorSummaries",
        "Id",
        &[
            "Id",
            "Name",
            "Description",
            "ServerType",
            "AuthType",
            "ActivationStatus",
        ],
    )
}

pub(super) fn list_agentic_contexts() -> Result<OperationOverlay, NameError> {
    keyed_listing(
        "AgenticContextSummaries",
        "Id",
        &["Id", "Name", "Description", "ContextType"],
    )
}

pub(super) fn list_agentic_persona_configurations() -> Result<OperationOverlay, NameError> {
    keyed_listing(
        "AgenticPersonaConfigurationSummaries",
        "Id",
        &["Id", "Name", "Description"],
    )
}

fn keyed_listing(
    items: &str,
    key: &str,
    queryable: &[&str],
) -> Result<OperationOverlay, NameError> {
    let mut operation = inventory(
        items,
        Identity::Key(paths(&[key])?),
        token("NextToken", "NextToken")?,
        Scope::Region,
    )?;
    operation.queryable = paths(queryable)?;
    Ok(operation)
}
