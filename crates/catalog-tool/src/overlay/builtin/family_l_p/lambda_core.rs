use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateNetworkConnector,
            CreateRuntime,
            CreateRuntimeAlias,
            CreateRuntimeVersion,
            DeleteNetworkConnector,
            DeleteRuntime,
            DeleteRuntimeAlias,
            DeleteRuntimeVersion,
            RestoreRuntime,
            UpdateNetworkConnector,
            UpdateRuntime,
            UpdateRuntimeAlias,
            UpdateRuntimeVersion
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        ops![
            GetNetworkConnector,
            GetRuntime,
            GetRuntimeAlias,
            GetRuntimeVersion,
            ListNetworkConnectorVersions,
            ListRuntimeAliases,
            ListRuntimeVersions
        ],
        "Runtime and connector detail needs a discovered identity/version and a separate output safety/identity contract; only connector summaries are authorized.",
    ),
    Group::deny(ops![ListRuntimes], DenyReason::ReferenceData),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListNetworkConnectors",
    "NetworkConnectors",
    Id::Arn("Arn"),
    Some(("Marker", "NextMarker")),
    &["Arn", "Name", "Id", "Type", "State", "LatestVersionArn"],
    None,
)];

define_overlay!("lambda-core", GROUPS, RESOURCES);
