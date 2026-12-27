use super::rows::{BindingSpec, NEXT, Row};

const ROWS: &[Row] = plans! {
    GetWorkspaceInstance => "$", Key(&["WorkspaceInstanceId"]), WORKSPACE_INSTANCE_FIELDS,
        bindings: &[BindingSpec::same("WorkspaceInstanceId", "ListWorkspaceInstances")];
    ListWorkspaceInstances => "WorkspaceInstances", Key(&["WorkspaceInstanceId"]),
        WORKSPACE_INSTANCE_FIELDS, tokens: NEXT, page_size: Some(25);
};

reviewed_service! {
    "workspaces-instances", ROWS;
    Mutating => "AssociateVolume CreateVolume CreateWorkspaceInstance DeleteVolume DeleteWorkspaceInstance DisassociateVolume ModifyVolume TagResource UntagResource";
    ReferenceData => "ListInstanceTypes ListRegions";
    TagOnly => "ListTagsForResource";
}

const WORKSPACE_INSTANCE_FIELDS: &[&str] = &["ProvisionState", "WorkspaceInstanceId"];
