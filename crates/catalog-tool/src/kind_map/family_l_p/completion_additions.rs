use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{CfnMapping, MappingSource};

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    cfn: &[
        CfnMapping::canonical("AWS::PCAConnectorAD::Template"),
        CfnMapping::canonical("AWS::PCAConnectorAD::TemplateGroupAccessControlEntry"),
        CfnMapping::canonical("AWS::PCAConnectorAD::ServicePrincipalName"),
        CfnMapping::canonical("AWS::Notifications::EventRule"),
        CfnMapping::canonical("AWS::OpenSearchServerless::AccessPolicy"),
        CfnMapping::canonical("AWS::OpenSearchServerless::LifecyclePolicy"),
        CfnMapping::canonical("AWS::OpenSearchServerless::SecurityPolicy"),
        CfnMapping::canonical("AWS::OpenSearchServerless::SecurityConfig"),
        CfnMapping::canonical("AWS::MediaConnect::SourceEndpoint"),
        CfnMapping::canonical("AWS::MediaConnect::DestinationEndpoint"),
        CfnMapping::canonical("AWS::NetworkMonitor::Probe"),
        CfnMapping::canonical("AWS::NeptuneGraph::PrivateGraphEndpoint"),
        CfnMapping::canonical("AWS::Lex::BotAlias"),
        CfnMapping::canonical("AWS::Lex::BotVersion"),
        CfnMapping::canonical("AWS::Macie::Member"),
        CfnMapping::canonical("AWS::Proton::EnvironmentAccountConnection"),
        CfnMapping::canonical("AWS::Omics::WorkflowVersion"),
        CfnMapping::canonical("AWS::MediaLive::ChannelPlacementGroup"),
        CfnMapping::canonical("AWS::MediaLive::Node"),
    ],
    api_only: api_only_rows![
        "AWS::ApiOnly::NetworkFirewallPolicyV2" => "Next Generation Network Firewall policy identified by ARN; no exact pinned CloudFormation type exists",
        "AWS::ApiOnly::MediaConnectGatewayInstance" => "Account-owned MediaConnect gateway installation identified by GatewayInstanceArn; no exact pinned CloudFormation resource type exists",
        "AWS::ApiOnly::MacieClassificationScope" => "Account-owned Macie classification-scope configuration identified by id; not classification results or sensitive-data occurrences and no exact pinned CloudFormation type exists",
        "AWS::ApiOnly::MacieSensitivityInspectionTemplate" => "Account-owned Macie sensitivity inspection template summary identified by id; not sensitive-data content and no exact pinned CloudFormation type exists",
        "AWS::ApiOnly::ProtonEnvironmentTemplateVersion" => "Native ARN identifies an environment template version distinct from its template; pinned CloudFormation exposes no exact version type",
        "AWS::ApiOnly::ProtonServiceTemplateVersion" => "Native ARN identifies a service template version distinct from its template; pinned CloudFormation exposes no exact version type",
        "AWS::ApiOnly::OmicsAnnotationStoreVersion" => "Native versionArn identifies annotation-store version metadata distinct from the store; pinned CloudFormation exposes no exact version type",
        "AWS::ApiOnly::OmicsReference" => "Account-owned genome reference resource identified by native ARN within its reference store; list returns resource integrity metadata, not sequence bytes, and no exact pinned CloudFormation type exists",
    ],
    operations: operation_rows![
        "network-firewall" => {
            "ListFirewallPoliciesV2" => "AWS::ApiOnly::NetworkFirewallPolicyV2",
        },
        "pca-connector-ad" => {
            "ListTemplates" => "AWS::PCAConnectorAD::Template",
            "ListTemplateGroupAccessControlEntries" => "AWS::PCAConnectorAD::TemplateGroupAccessControlEntry",
            "ListServicePrincipalNames" => "AWS::PCAConnectorAD::ServicePrincipalName",
        },
        "notifications" => {
            "ListEventRules" => "AWS::Notifications::EventRule",
        },
        "opensearchserverless" => {
            "ListAccessPolicies" => "AWS::OpenSearchServerless::AccessPolicy",
            "ListLifecyclePolicies" => "AWS::OpenSearchServerless::LifecyclePolicy",
            "ListSecurityPolicies" => "AWS::OpenSearchServerless::SecurityPolicy",
            "ListSecurityConfigs" => "AWS::OpenSearchServerless::SecurityConfig",
        },
        "mediaconnect" => {
            "ListGatewayInstances" => "AWS::ApiOnly::MediaConnectGatewayInstance",
            "ListSourceEndpoints" => "AWS::MediaConnect::SourceEndpoint",
            "ListDestinationEndpoints" => "AWS::MediaConnect::DestinationEndpoint",
        },
        "networkmonitor" => {
            "GetMonitor" => "AWS::NetworkMonitor::Probe",
        },
        "neptune-graph" => {
            "ListPrivateGraphEndpoints" => "AWS::NeptuneGraph::PrivateGraphEndpoint",
        },
        "lex-models-v2" => {
            "ListBotAliases" => "AWS::Lex::BotAlias",
            "ListBotVersions" => "AWS::Lex::BotVersion",
        },
        "macie2" => {
            "ListMembers" => "AWS::Macie::Member",
            "ListClassificationScopes" => "AWS::ApiOnly::MacieClassificationScope",
            "ListSensitivityInspectionTemplates" => "AWS::ApiOnly::MacieSensitivityInspectionTemplate",
        },
        "proton" => {
            "ListEnvironmentAccountConnections" => "AWS::Proton::EnvironmentAccountConnection",
            "ListEnvironmentTemplateVersions" => "AWS::ApiOnly::ProtonEnvironmentTemplateVersion",
            "ListServiceTemplateVersions" => "AWS::ApiOnly::ProtonServiceTemplateVersion",
        },
        "omics" => {
            "ListAnnotationStoreVersions" => "AWS::ApiOnly::OmicsAnnotationStoreVersion",
            "ListWorkflowVersions" => "AWS::Omics::WorkflowVersion",
            "ListReferences" => "AWS::ApiOnly::OmicsReference",
        },
        "medialive" => {
            "ListChannelPlacementGroups" => "AWS::MediaLive::ChannelPlacementGroup",
            "ListNodes" => "AWS::MediaLive::Node",
        },
    ],
    relations: relation_rows![
        request_account_region => "AWS::PCAConnectorAD::Template" => "ConnectorArn" => "AWS::PCAConnectorAD::Connector" => "Arn" => "IN_CONNECTOR",
        request_account_region => "AWS::PCAConnectorAD::TemplateGroupAccessControlEntry" => "TemplateArn" => "AWS::PCAConnectorAD::Template" => "Arn" => "IN_TEMPLATE",
        request_account_region => "AWS::PCAConnectorAD::ServicePrincipalName" => "DirectoryRegistrationArn" => "AWS::PCAConnectorAD::DirectoryRegistration" => "Arn" => "IN_DIRECTORY_REGISTRATION",
        request_account_region => "AWS::Notifications::EventRule" => "notificationConfigurationArn" => "AWS::Notifications::NotificationConfiguration" => "arn" => "IN_CONFIGURATION",
        request_account_region => "AWS::NetworkMonitor::Probe" => "monitorName" => "AWS::NetworkMonitor::Monitor" => "monitorName" => "IN_MONITOR",
        request_account_region => "AWS::NeptuneGraph::PrivateGraphEndpoint" => "graphIdentifier" => "AWS::NeptuneGraph::Graph" => "id" => "IN_GRAPH",
        request_account_region => "AWS::Lex::BotAlias" => "botId" => "AWS::Lex::Bot" => "botId" => "IN_BOT",
        request_account_region => "AWS::Lex::BotVersion" => "botId" => "AWS::Lex::Bot" => "botId" => "IN_BOT",
        request_account_region => "AWS::ApiOnly::ProtonEnvironmentTemplateVersion" => "templateName" => "AWS::Proton::EnvironmentTemplate" => "name" => "VERSION_OF",
        request_account_region => "AWS::ApiOnly::ProtonServiceTemplateVersion" => "templateName" => "AWS::Proton::ServiceTemplate" => "name" => "VERSION_OF",
        request_account_region => "AWS::ApiOnly::OmicsAnnotationStoreVersion" => "name" => "AWS::Omics::AnnotationStore" => "name" => "VERSION_OF",
        request_account_region => "AWS::Omics::WorkflowVersion" => "workflowId" => "AWS::Omics::Workflow" => "id" => "VERSION_OF",
        request_account_region => "AWS::MediaLive::ChannelPlacementGroup" => "ClusterId" => "AWS::MediaLive::Cluster" => "Id" => "IN_CLUSTER",
        request_account_region => "AWS::MediaLive::Node" => "ClusterId" => "AWS::MediaLive::Cluster" => "Id" => "IN_CLUSTER",
        request_account_region => "AWS::ApiOnly::OmicsReference" => "referenceStoreId" => "AWS::Omics::ReferenceStore" => "id" => "IN_REFERENCE_STORE",
        selected_account_region => "AWS::ApiOnly::MediaConnectGatewayInstance" => "GatewayArn" => "AWS::MediaConnect::Gateway" => "GatewayArn" => "IN_GATEWAY",
    ],
    ..super::super::EMPTY
};
