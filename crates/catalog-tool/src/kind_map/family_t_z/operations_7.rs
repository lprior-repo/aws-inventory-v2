use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "verifiedpermissions",
        "GetPolicyStore",
        "AWS::VerifiedPermissions::PolicyStore",
    ),
    operation(
        "verifiedpermissions",
        "GetPolicyStoreAlias",
        "AWS::VerifiedPermissions::PolicyStoreAlias",
    ),
    operation(
        "verifiedpermissions",
        "GetIdentitySource",
        "AWS::VerifiedPermissions::IdentitySource",
    ),
    operation("wickr", "GetNetwork", "AWS::Wickr::Network"),
    operation("wisdom", "GetAssistant", "AWS::Wisdom::Assistant"),
    operation("wisdom", "GetKnowledgeBase", "AWS::Wisdom::KnowledgeBase"),
    operation(
        "workspaces-instances",
        "GetWorkspaceInstance",
        "AWS::WorkspacesInstances::WorkspaceInstance",
    ),
    operation(
        "workspaces-thin-client",
        "GetDevice",
        "AWS::ApiOnly::WorkSpacesThinClientDevice",
    ),
    operation(
        "workspaces-thin-client",
        "GetEnvironment",
        "AWS::ApiOnly::WorkSpacesThinClientEnvironment",
    ),
    operation(
        "workspaces-web",
        "GetBrowserSettings",
        "AWS::WorkSpacesWeb::BrowserSettings",
    ),
    operation(
        "workspaces-web",
        "GetDataProtectionSettings",
        "AWS::WorkSpacesWeb::DataProtectionSettings",
    ),
    operation(
        "workspaces-web",
        "GetIpAccessSettings",
        "AWS::WorkSpacesWeb::IpAccessSettings",
    ),
    operation(
        "workspaces-web",
        "GetNetworkSettings",
        "AWS::WorkSpacesWeb::NetworkSettings",
    ),
    operation("workspaces-web", "GetPortal", "AWS::WorkSpacesWeb::Portal"),
    operation(
        "workspaces-web",
        "GetSessionLogger",
        "AWS::WorkSpacesWeb::SessionLogger",
    ),
    operation(
        "workspaces-web",
        "GetTrustStore",
        "AWS::WorkSpacesWeb::TrustStore",
    ),
    operation(
        "workspaces-web",
        "GetUserAccessLoggingSettings",
        "AWS::WorkSpacesWeb::UserAccessLoggingSettings",
    ),
    operation(
        "workspaces-web",
        "GetUserSettings",
        "AWS::WorkSpacesWeb::UserSettings",
    ),
    operation(
        "workmail",
        "DescribeOrganization",
        "AWS::ApiOnly::WorkMailOrganization",
    ),
    operation("xray", "GetGroup", "AWS::XRay::Group"),
    operation(
        "wisdom",
        "GetAssistantAssociation",
        "AWS::Wisdom::AssistantAssociation",
    ),
];
