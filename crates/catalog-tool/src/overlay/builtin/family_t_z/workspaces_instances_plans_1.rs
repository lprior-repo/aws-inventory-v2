use super::rows::{BindingSpec, Row};
use crate::overlay::{NameError, OperationOverlay};

const ROWS: &[Row] = &[
    Row::key(
        "GetWorkspaceInstance",
        "$",
        &["WorkspaceInstanceId"],
        None,
        &["ProvisionState", "WorkspaceInstanceId"],
    )
    .bind(&[BindingSpec::From(
        "WorkspaceInstanceId",
        "ListWorkspaceInstances",
        "WorkspaceInstanceId",
    )]),
    Row::key(
        "ListWorkspaceInstances",
        "WorkspaceInstances",
        &["WorkspaceInstanceId"],
        Some(("NextToken", "NextToken")),
        &["ProvisionState", "WorkspaceInstanceId"],
    )
    .page(25),
];

pub(super) fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(ROWS)
}
