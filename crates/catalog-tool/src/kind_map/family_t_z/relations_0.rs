use crate::kind_map::RelationMapping;
use crate::kind_map::relation_selectors::relation_rows;

pub(super) const ENTRIES: &[RelationMapping<'static>] = relation_rows![
    selected_account_region => "AWS::Transfer::Agreement" => "ServerId" => "AWS::Transfer::Server" => "ServerId" => "ON_SERVER",
    selected_account_region => "AWS::Transfer::Agreement" => "LocalProfileId" => "AWS::Transfer::Profile" => "ProfileId" => "USES_LOCAL_PROFILE",
    selected_account_region => "AWS::Transfer::Agreement" => "PartnerProfileId" => "AWS::Transfer::Profile" => "ProfileId" => "USES_PARTNER_PROFILE",
    selected_account_region => "AWS::WorkSpacesWeb::Portal" => "browserSettingsArn" => "AWS::WorkSpacesWeb::BrowserSettings" => "browserSettingsArn" => "USES_BROWSER_SETTINGS",
    selected_account_region => "AWS::WorkSpacesWeb::Portal" => "networkSettingsArn" => "AWS::WorkSpacesWeb::NetworkSettings" => "networkSettingsArn" => "USES_NETWORK_SETTINGS",
    selected_account_region => "AWS::WorkSpacesWeb::Portal" => "userSettingsArn" => "AWS::WorkSpacesWeb::UserSettings" => "userSettingsArn" => "USES_USER_SETTINGS",
    selected_account_region => "AWS::WorkSpacesWeb::Portal" => "trustStoreArn" => "AWS::WorkSpacesWeb::TrustStore" => "trustStoreArn" => "USES_TRUST_STORE",
    selected_account_region => "AWS::WorkSpacesWeb::Portal" => "dataProtectionSettingsArn" => "AWS::WorkSpacesWeb::DataProtectionSettings" => "dataProtectionSettingsArn" => "USES_DATA_PROTECTION_SETTINGS",
    selected_account_region => "AWS::WorkSpacesWeb::Portal" => "ipAccessSettingsArn" => "AWS::WorkSpacesWeb::IpAccessSettings" => "ipAccessSettingsArn" => "USES_IP_ACCESS_SETTINGS",
    selected_account_region => "AWS::WorkSpacesWeb::Portal" => "sessionLoggerArn" => "AWS::WorkSpacesWeb::SessionLogger" => "sessionLoggerArn" => "USES_SESSION_LOGGER",
    selected_account_region => "AWS::WorkSpacesWeb::Portal" => "userAccessLoggingSettingsArn" => "AWS::WorkSpacesWeb::UserAccessLoggingSettings" => "userAccessLoggingSettingsArn" => "USES_USER_ACCESS_LOGGING_SETTINGS",
    selected_account_region => "AWS::Wisdom::AssistantAssociation" => "assistantArn" => "AWS::Wisdom::Assistant" => "assistantArn" => "FOR_ASSISTANT",
    selected_account_region => "AWS::Wisdom::AssistantAssociation" => "associationData.knowledgeBaseAssociation.knowledgeBaseArn" => "AWS::Wisdom::KnowledgeBase" => "knowledgeBaseArn" => "USES_KNOWLEDGE_BASE",
    selected_account_region => "AWS::VpcLattice::ServiceNetworkServiceAssociation" => "serviceNetworkArn" => "AWS::VpcLattice::ServiceNetwork" => "arn" => "IN_SERVICE_NETWORK",
    selected_account_region => "AWS::VpcLattice::ServiceNetworkServiceAssociation" => "serviceArn" => "AWS::VpcLattice::Service" => "arn" => "ASSOCIATES_SERVICE",
    selected_account_region => "AWS::WorkSpaces::Workspace" => "DirectoryId" => "AWS::WorkSpaces::Directory" => "DirectoryId" => "IN_DIRECTORY",
    selected_account_region => "AWS::WorkSpaces::Workspace" => "BundleId" => "AWS::ApiOnly::WorkSpacesBundle" => "BundleId" => "USES_BUNDLE",
];
