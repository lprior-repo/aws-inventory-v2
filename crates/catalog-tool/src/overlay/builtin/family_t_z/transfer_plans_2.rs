use super::rows::{BindingSpec, NEXT, Row};

pub(super) const ROWS: &[Row] = plans! {
    ListProfiles => "Profiles", Arn("Arn"), &["Arn", "ProfileId", "As2Id", "ProfileType"], tokens: NEXT,
        page_size: Some(100);
    ListServers => "Servers", Arn("Arn"),
        &[
            "Arn", "Domain", "IdentityProviderType", "EndpointType", "LoggingRole", "ServerId", "State",
            "UserCount",
        ], tokens: NEXT, page_size: Some(100);
    ListUsers => "Users", Arn("Arn"),
        &["Arn", "HomeDirectory", "HomeDirectoryType", "Role", "SshPublicKeyCount", "UserName"],
        tokens: NEXT, page_size: Some(100), bindings: &[BindingSpec::same("ServerId", "ListServers")];
    ListWebApps => "WebApps", Arn("Arn"),
        &["Arn", "WebAppId", "AccessEndpoint", "WebAppEndpoint", "EndpointType"], tokens: NEXT,
        page_size: Some(100);
    ListWorkflows => "Workflows", Arn("Arn"), &["WorkflowId", "Description", "Arn"], tokens: NEXT,
        page_size: Some(100);
};
