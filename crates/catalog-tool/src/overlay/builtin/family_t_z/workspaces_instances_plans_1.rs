use super::rows::{NEXT, Row};

pub(super) const ROWS: &[Row] = &[
    Row::get_key(
        "GetWorkspaceInstance",
        "$",
        &["WorkspaceInstanceId"],
        &["ProvisionState", "WorkspaceInstanceId"],
    )
    .same("WorkspaceInstanceId", "ListWorkspaceInstances"),
    Row::list_key(
        "ListWorkspaceInstances",
        "WorkspaceInstances",
        &["WorkspaceInstanceId"],
        NEXT,
        25,
        &["ProvisionState", "WorkspaceInstanceId"],
    ),
];
