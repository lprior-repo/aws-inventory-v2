use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::operation;
use crate::kind_map::{ApiOnlyMapping, CfnMapping, MappingSource};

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
    api_only: &[
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::NetworkFirewallPolicyV2",
            reason: "Next Generation Network Firewall policy identified by ARN; no exact pinned CloudFormation type exists",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::MediaConnectGatewayInstance",
            reason: "Account-owned MediaConnect gateway installation identified by GatewayInstanceArn; no exact pinned CloudFormation resource type exists",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::MacieClassificationScope",
            reason: "Account-owned Macie classification-scope configuration identified by id; not classification results or sensitive-data occurrences and no exact pinned CloudFormation type exists",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::MacieSensitivityInspectionTemplate",
            reason: "Account-owned Macie sensitivity inspection template summary identified by id; not sensitive-data content and no exact pinned CloudFormation type exists",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::ProtonEnvironmentTemplateVersion",
            reason: "Native ARN identifies an environment template version distinct from its template; pinned CloudFormation exposes no exact version type",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::ProtonServiceTemplateVersion",
            reason: "Native ARN identifies a service template version distinct from its template; pinned CloudFormation exposes no exact version type",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::OmicsAnnotationStoreVersion",
            reason: "Native versionArn identifies annotation-store version metadata distinct from the store; pinned CloudFormation exposes no exact version type",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::OmicsReference",
            reason: "Account-owned genome reference resource identified by native ARN within its reference store; list returns resource integrity metadata, not sequence bytes, and no exact pinned CloudFormation type exists",
        },
    ],
    operations: &[
        operation(
            "network-firewall",
            "ListFirewallPoliciesV2",
            "AWS::ApiOnly::NetworkFirewallPolicyV2",
        ),
        operation(
            "pca-connector-ad",
            "ListTemplates",
            "AWS::PCAConnectorAD::Template",
        ),
        operation(
            "pca-connector-ad",
            "ListTemplateGroupAccessControlEntries",
            "AWS::PCAConnectorAD::TemplateGroupAccessControlEntry",
        ),
        operation(
            "pca-connector-ad",
            "ListServicePrincipalNames",
            "AWS::PCAConnectorAD::ServicePrincipalName",
        ),
        operation(
            "notifications",
            "ListEventRules",
            "AWS::Notifications::EventRule",
        ),
        operation(
            "opensearchserverless",
            "ListAccessPolicies",
            "AWS::OpenSearchServerless::AccessPolicy",
        ),
        operation(
            "opensearchserverless",
            "ListLifecyclePolicies",
            "AWS::OpenSearchServerless::LifecyclePolicy",
        ),
        operation(
            "opensearchserverless",
            "ListSecurityPolicies",
            "AWS::OpenSearchServerless::SecurityPolicy",
        ),
        operation(
            "opensearchserverless",
            "ListSecurityConfigs",
            "AWS::OpenSearchServerless::SecurityConfig",
        ),
        operation(
            "mediaconnect",
            "ListGatewayInstances",
            "AWS::ApiOnly::MediaConnectGatewayInstance",
        ),
        operation(
            "mediaconnect",
            "ListSourceEndpoints",
            "AWS::MediaConnect::SourceEndpoint",
        ),
        operation(
            "mediaconnect",
            "ListDestinationEndpoints",
            "AWS::MediaConnect::DestinationEndpoint",
        ),
        operation("networkmonitor", "GetMonitor", "AWS::NetworkMonitor::Probe"),
        operation(
            "neptune-graph",
            "ListPrivateGraphEndpoints",
            "AWS::NeptuneGraph::PrivateGraphEndpoint",
        ),
        operation("lex-models-v2", "ListBotAliases", "AWS::Lex::BotAlias"),
        operation("lex-models-v2", "ListBotVersions", "AWS::Lex::BotVersion"),
        operation("macie2", "ListMembers", "AWS::Macie::Member"),
        operation(
            "macie2",
            "ListClassificationScopes",
            "AWS::ApiOnly::MacieClassificationScope",
        ),
        operation(
            "macie2",
            "ListSensitivityInspectionTemplates",
            "AWS::ApiOnly::MacieSensitivityInspectionTemplate",
        ),
        operation(
            "proton",
            "ListEnvironmentAccountConnections",
            "AWS::Proton::EnvironmentAccountConnection",
        ),
        operation(
            "proton",
            "ListEnvironmentTemplateVersions",
            "AWS::ApiOnly::ProtonEnvironmentTemplateVersion",
        ),
        operation(
            "proton",
            "ListServiceTemplateVersions",
            "AWS::ApiOnly::ProtonServiceTemplateVersion",
        ),
        operation(
            "omics",
            "ListAnnotationStoreVersions",
            "AWS::ApiOnly::OmicsAnnotationStoreVersion",
        ),
        operation(
            "omics",
            "ListWorkflowVersions",
            "AWS::Omics::WorkflowVersion",
        ),
        operation("omics", "ListReferences", "AWS::ApiOnly::OmicsReference"),
        operation(
            "medialive",
            "ListChannelPlacementGroups",
            "AWS::MediaLive::ChannelPlacementGroup",
        ),
        operation("medialive", "ListNodes", "AWS::MediaLive::Node"),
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
