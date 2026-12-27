use super::rows::{BindingSpec, NEXT, Row};

pub(super) const ROWS: &[Row] = plans! {
    GetWorkspaceInstance => "$", Key(&["WorkspaceInstanceId"]), WORKSPACE_INSTANCE_FIELDS,
        bindings: &[BindingSpec::same("WorkspaceInstanceId", "ListWorkspaceInstances")];
    ListWorkspaceInstances => "WorkspaceInstances", Key(&["WorkspaceInstanceId"]),
        WORKSPACE_INSTANCE_FIELDS, tokens: NEXT, page_size: Some(25);
};

const WORKSPACE_INSTANCE_FIELDS: &[&str] = &["ProvisionState", "WorkspaceInstanceId"];
