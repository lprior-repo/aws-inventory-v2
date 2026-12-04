use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "verifiedpermissions" => {
        "GetPolicyStore" => "AWS::VerifiedPermissions::PolicyStore",
        "GetPolicyStoreAlias" => "AWS::VerifiedPermissions::PolicyStoreAlias",
        "GetIdentitySource" => "AWS::VerifiedPermissions::IdentitySource",
    },
    "wickr" => {
        "GetNetwork" => "AWS::Wickr::Network",
    },
    "wisdom" => {
        "GetAssistant" => "AWS::Wisdom::Assistant",
        "GetKnowledgeBase" => "AWS::Wisdom::KnowledgeBase",
    },
    "workspaces-instances" => {
        "GetWorkspaceInstance" => "AWS::WorkspacesInstances::WorkspaceInstance",
    },
    "workspaces-thin-client" => {
        "GetDevice" => "AWS::ApiOnly::WorkSpacesThinClientDevice",
        "GetEnvironment" => "AWS::ApiOnly::WorkSpacesThinClientEnvironment",
    },
    "workspaces-web" => {
        "GetBrowserSettings" => "AWS::WorkSpacesWeb::BrowserSettings",
        "GetDataProtectionSettings" => "AWS::WorkSpacesWeb::DataProtectionSettings",
        "GetIpAccessSettings" => "AWS::WorkSpacesWeb::IpAccessSettings",
        "GetNetworkSettings" => "AWS::WorkSpacesWeb::NetworkSettings",
        "GetPortal" => "AWS::WorkSpacesWeb::Portal",
        "GetSessionLogger" => "AWS::WorkSpacesWeb::SessionLogger",
        "GetTrustStore" => "AWS::WorkSpacesWeb::TrustStore",
        "GetUserAccessLoggingSettings" => "AWS::WorkSpacesWeb::UserAccessLoggingSettings",
        "GetUserSettings" => "AWS::WorkSpacesWeb::UserSettings",
    },
    "workmail" => {
        "DescribeOrganization" => "AWS::ApiOnly::WorkMailOrganization",
    },
    "xray" => {
        "GetGroup" => "AWS::XRay::Group",
    },
    "wisdom" => {
        "GetAssistantAssociation" => "AWS::Wisdom::AssistantAssociation",
    },
];
