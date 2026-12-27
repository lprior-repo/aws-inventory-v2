use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateNetworkConnector",
            "CreateRuntime",
            "CreateRuntimeAlias",
            "CreateRuntimeVersion",
            "DeleteNetworkConnector",
            "DeleteRuntime",
            "DeleteRuntimeAlias",
            "DeleteRuntimeVersion",
            "RestoreRuntime",
            "UpdateNetworkConnector",
            "UpdateRuntime",
            "UpdateRuntimeAlias",
            "UpdateRuntimeVersion",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
            "GetNetworkConnector",
            "GetRuntime",
            "GetRuntimeAlias",
            "GetRuntimeVersion",
            "ListNetworkConnectorVersions",
            "ListRuntimeAliases",
            "ListRuntimeVersions",
        ],
        "Runtime and connector detail needs a discovered identity/version and a separate output safety/identity contract; only connector summaries are authorized.",
    ),
    Group::deny(&["ListRuntimes"], DenyReason::ReferenceData),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListNetworkConnectors",
    "NetworkConnectors",
    Id::Arn("Arn"),
    Some(("Marker", "NextMarker")),
    &["Arn", "Name", "Id", "Type", "State", "LatestVersionArn"],
    None,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("lambda-core", GROUPS, RESOURCES)
}
