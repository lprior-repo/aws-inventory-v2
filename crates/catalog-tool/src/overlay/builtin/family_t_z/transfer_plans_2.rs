use super::rows::{NEXT, Row};

pub(super) const ROWS: &[Row] = &[
    Row::list_arn(
        "ListProfiles",
        "Profiles",
        "Arn",
        NEXT,
        100,
        &["Arn", "ProfileId", "As2Id", "ProfileType"],
    ),
    Row::list_arn(
        "ListServers",
        "Servers",
        "Arn",
        NEXT,
        100,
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
    ),
    Row::list_arn(
        "ListUsers",
        "Users",
        "Arn",
        NEXT,
        100,
        &[
            "Arn",
            "HomeDirectory",
            "HomeDirectoryType",
            "Role",
            "SshPublicKeyCount",
            "UserName",
        ],
    )
    .same("ServerId", "ListServers"),
    Row::list_arn(
        "ListWebApps",
        "WebApps",
        "Arn",
        NEXT,
        100,
        &[
            "Arn",
            "WebAppId",
            "AccessEndpoint",
            "WebAppEndpoint",
            "EndpointType",
        ],
    ),
    Row::list_arn(
        "ListWorkflows",
        "Workflows",
        "Arn",
        NEXT,
        100,
        &["WorkflowId", "Description", "Arn"],
    ),
];
