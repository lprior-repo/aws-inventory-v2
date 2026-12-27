use crate::kind_map::MappingSource;
use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::api_only_rows;

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    cfn: crate::kind_map::source::canonical_rows![
        PCAConnectorAD => [Template, TemplateGroupAccessControlEntry, ServicePrincipalName],
        Notifications => [EventRule],
        OpenSearchServerless => [AccessPolicy, LifecyclePolicy, SecurityPolicy, SecurityConfig],
        MediaConnect => [SourceEndpoint, DestinationEndpoint],
        NetworkMonitor => [Probe],
        NeptuneGraph => [PrivateGraphEndpoint],
        Lex => [BotAlias, BotVersion],
        Macie => [Member],
        Proton => [EnvironmentAccountConnection],
        Omics => [WorkflowVersion],
        MediaLive => [ChannelPlacementGroup, Node],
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
        "network-firewall" => { ApiOnly::NetworkFirewallPolicyV2 => [ListFirewallPoliciesV2] },
        "pca-connector-ad" => {
            PCAConnectorAD::Template => [ListTemplates],
            PCAConnectorAD::TemplateGroupAccessControlEntry => [ListTemplateGroupAccessControlEntries],
            PCAConnectorAD::ServicePrincipalName => [ListServicePrincipalNames],
        },
        "notifications" => { Notifications::EventRule => [ListEventRules] },
        "opensearchserverless" => {
            OpenSearchServerless::AccessPolicy => [ListAccessPolicies],
            OpenSearchServerless::LifecyclePolicy => [ListLifecyclePolicies],
            OpenSearchServerless::SecurityPolicy => [ListSecurityPolicies],
            OpenSearchServerless::SecurityConfig => [ListSecurityConfigs],
        },
        "mediaconnect" => {
            ApiOnly::MediaConnectGatewayInstance => [ListGatewayInstances],
            MediaConnect::SourceEndpoint => [ListSourceEndpoints],
            MediaConnect::DestinationEndpoint => [ListDestinationEndpoints],
        },
        "networkmonitor" => { NetworkMonitor::Probe => [GetMonitor] },
        "neptune-graph" => { NeptuneGraph::PrivateGraphEndpoint => [ListPrivateGraphEndpoints] },
        "lex-models-v2" => {
            Lex::BotAlias => [ListBotAliases],
            Lex::BotVersion => [ListBotVersions],
        },
        "macie2" => {
            Macie::Member => [ListMembers],
            ApiOnly::MacieClassificationScope => [ListClassificationScopes],
            ApiOnly::MacieSensitivityInspectionTemplate => [ListSensitivityInspectionTemplates],
        },
        "proton" => {
            Proton::EnvironmentAccountConnection => [ListEnvironmentAccountConnections],
            ApiOnly::ProtonEnvironmentTemplateVersion => [ListEnvironmentTemplateVersions],
            ApiOnly::ProtonServiceTemplateVersion => [ListServiceTemplateVersions],
        },
        "omics" => {
            ApiOnly::OmicsAnnotationStoreVersion => [ListAnnotationStoreVersions],
            Omics::WorkflowVersion => [ListWorkflowVersions],
            ApiOnly::OmicsReference => [ListReferences],
        },
        "medialive" => {
            MediaLive::ChannelPlacementGroup => [ListChannelPlacementGroups],
            MediaLive::Node => [ListNodes],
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
