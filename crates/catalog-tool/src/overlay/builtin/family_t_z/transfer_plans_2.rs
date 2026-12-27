use super::rows::{BindingSpec, Row};
use crate::overlay::{NameError, OperationOverlay};

const ROWS: &[Row] = &[
    Row::arn(
        "ListProfiles",
        "Profiles",
        "Arn",
        Some(("NextToken", "NextToken")),
        &["Arn", "ProfileId", "As2Id", "ProfileType"],
    )
    .page(100),
    Row::arn(
        "ListServers",
        "Servers",
        "Arn",
        Some(("NextToken", "NextToken")),
        &[
            "Arn",
            "Domain",
            "IdentityProviderType",
            "EndpointType",
            "LoggingRole",
            "ServerId",
            "State",
            "UserCount",
        ],
    )
    .page(100),
    Row::arn(
        "ListUsers",
        "Users",
        "Arn",
        Some(("NextToken", "NextToken")),
        &[
            "Arn",
            "HomeDirectory",
            "HomeDirectoryType",
            "Role",
            "SshPublicKeyCount",
            "UserName",
        ],
    )
    .bind(&[BindingSpec::From("ServerId", "ListServers", "ServerId")])
    .page(100),
    Row::arn(
        "ListWebApps",
        "WebApps",
        "Arn",
        Some(("NextToken", "NextToken")),
        &[
            "Arn",
            "WebAppId",
            "AccessEndpoint",
            "WebAppEndpoint",
            "EndpointType",
        ],
    )
    .page(100),
    Row::arn(
        "ListWorkflows",
        "Workflows",
        "Arn",
        Some(("NextToken", "NextToken")),
        &["WorkflowId", "Description", "Arn"],
    )
    .page(100),
];

pub(super) fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(ROWS)
}
