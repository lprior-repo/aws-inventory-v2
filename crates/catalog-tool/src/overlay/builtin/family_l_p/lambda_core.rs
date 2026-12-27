use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "lambda-core", &[
    inventory!(Region "ListNetworkConnectors", "NetworkConnectors", Id::Arn("Arn"), ("Marker", "NextMarker"),
    &["Arn", "Name", "Id", "Type", "State", "LatestVersionArn"]),
];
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
}
