use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateNetworkConnector, CreateRuntime, CreateRuntimeAlias, CreateRuntimeVersion,
        DeleteNetworkConnector, DeleteRuntime, DeleteRuntimeAlias, DeleteRuntimeVersion,
        RestoreRuntime, UpdateNetworkConnector, UpdateRuntime, UpdateRuntimeAlias,
        UpdateRuntimeVersion,
    ],
    defer("Runtime and connector detail needs a discovered identity/version and a separate output safety/identity contract; only connector summaries are authorized.") => [
        GetNetworkConnector, GetRuntime, GetRuntimeAlias, GetRuntimeVersion,
        ListNetworkConnectorVersions, ListRuntimeAliases, ListRuntimeVersions,
    ],
    deny(DenyReason::ReferenceData) => [ListRuntimes],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListNetworkConnectors", "NetworkConnectors", Id::Arn("Arn"), ("Marker", "NextMarker"),
    &["Arn", "Name", "Id", "Type", "State", "LatestVersionArn"]),
];

define_overlay!("lambda-core", GROUPS, RESOURCES);
