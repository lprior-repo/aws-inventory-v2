use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "workspaces-web" => {
        "ListBrowserSettings" => "AWS::WorkSpacesWeb::BrowserSettings",
        "ListDataProtectionSettings" => "AWS::WorkSpacesWeb::DataProtectionSettings",
        "ListIpAccessSettings" => "AWS::WorkSpacesWeb::IpAccessSettings",
        "ListNetworkSettings" => "AWS::WorkSpacesWeb::NetworkSettings",
        "ListPortals" => "AWS::WorkSpacesWeb::Portal",
        "ListSessionLoggers" => "AWS::WorkSpacesWeb::SessionLogger",
        "ListTrustStores" => "AWS::WorkSpacesWeb::TrustStore",
        "ListUserAccessLoggingSettings" => "AWS::WorkSpacesWeb::UserAccessLoggingSettings",
        "ListUserSettings" => "AWS::WorkSpacesWeb::UserSettings",
    },
    "workspaces" => {
        "DescribeApplications" => "AWS::ApiOnly::WorkSpacesApplication",
        "DescribeConnectionAliases" => "AWS::WorkSpaces::ConnectionAlias",
        "DescribeIpGroups" => "AWS::WorkSpaces::WorkspaceIpGroup",
        "DescribeWorkspaceBundles" => "AWS::ApiOnly::WorkSpacesBundle",
        "DescribeWorkspaceDirectories" => "AWS::WorkSpaces::Directory",
        "DescribeWorkspaceImages" => "AWS::ApiOnly::WorkSpacesImage",
        "DescribeWorkspaces" => "AWS::WorkSpaces::Workspace",
        "DescribeWorkspacesPools" => "AWS::WorkSpaces::WorkspacesPool",
        "ListAccountLinks" => "AWS::ApiOnly::WorkSpacesAccountLink",
        "ListAccountModels" => "AWS::ApiOnly::WorkSpacesAccountModel",
        "ListAgenticConnectors" => "AWS::ApiOnly::WorkSpacesAgenticConnector",
        "ListAgenticContexts" => "AWS::ApiOnly::WorkSpacesAgenticContext",
        "ListAgenticPersonaConfigurations" => "AWS::ApiOnly::WorkSpacesAgenticPersonaConfiguration",
    },
    "xray" => {
        "GetGroups" => "AWS::XRay::Group",
        "GetSamplingRules" => "AWS::XRay::SamplingRule",
    },
];
