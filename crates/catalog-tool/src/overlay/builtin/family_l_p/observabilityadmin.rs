use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateCentralizationRuleForOrganization, CreateDatasetIntegration, CreateS3TableIntegration,
        CreateTelemetryPipeline, CreateConnector, CreateTelemetryRule,
        CreateTelemetryRuleForOrganization, DeleteCentralizationRuleForOrganization,
        DeleteDatasetIntegration, DeleteConnector, DeleteS3TableIntegration,
        DeleteTelemetryPipeline, DeleteTelemetryRule, DeleteTelemetryRuleForOrganization,
        PutConnectorTelemetryManifest, StartTelemetryEnrichment, StartTelemetryEvaluation,
        StartTelemetryEvaluationForOrganization, StartTelemetryPipelineRefresh,
        StartThirdPartyTelemetryEnrichment, StopTelemetryEnrichment, StopTelemetryEvaluation,
        StopTelemetryEvaluationForOrganization, StopThirdPartyTelemetryEnrichment, TagResource,
        UntagResource, UpdateCentralizationRuleForOrganization, UpdateDatasetIntegration,
        UpdateTelemetryPipeline, UpdateTelemetryRule, UpdateTelemetryRuleForOrganization,
    ],
    context("RuleIdentifier") => [
        GetCentralizationRuleForOrganization, GetTelemetryRule, GetTelemetryRuleForOrganization,
    ],
    context("Arn") => [GetDatasetIntegration, GetS3TableIntegration],
    summary => [
        GetTelemetryEnrichmentStatus, GetTelemetryEvaluationStatus,
        GetTelemetryEvaluationStatusForOrganization, ListResourceTelemetry,
        ListResourceTelemetryForOrganization,
    ],
    context("PipelineIdentifier") => [GetTelemetryPipeline],
    context("ResourceARN") => [ListTagsForResource],
    context("Records, Configuration") => [TestTelemetryPipeline],
    context("Configuration") => [ValidateTelemetryPipelineConfiguration],
    defer("Connector or third-party enrichment identifiers and response contents are not approved for inventory persistence.") => [
        GetConnector, GetConnectorTelemetryManifest, GetConnectorTelemetrySetup,
        GetThirdPartyTelemetryEnrichment, ListConnectors, ListResourcesByConnector,
        ListThirdPartyTelemetryEnrichments,
    ],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListCentralizationRulesForOrganization", "CentralizationRuleSummaries", Id::Arn("RuleArn"), Next,
    &[
        "RuleArn", "RuleName", "CreatorAccountId", "CreatedRegion", "TagPropagationStatus",
        "ContextGraphStatus", "DestinationAccountId", "DestinationRegion",
    ]),
    inventory!(Region "ListTelemetryRules", "TelemetryRuleSummaries", Id::Arn("RuleArn"), Next,
        &["RuleArn", "RuleName", "ResourceType", "TelemetryType"]),
    inventory!(Region "ListTelemetryRulesForOrganization", "TelemetryRuleSummaries", Id::Arn("RuleArn"), Next,
        &["RuleArn", "RuleName", "ResourceType", "TelemetryType"]),
    inventory!(Region "ListTelemetryPipelines", "PipelineSummaries", Id::Arn("Arn"), Next,
        &["Arn", "Name", "Status"], tags: "Tags"),
    inventory!(Region "ListS3TableIntegrations", "IntegrationSummaries", Id::Arn("Arn"), Next,
        &["Arn", "Status"]),
    inventory!(Region "ListDatasetIntegrations", "DatasetIntegrationSummaries", Id::Arn("Arn"), Next,
        &["Arn", "RoleArn"]),
];

define_overlay!("observabilityadmin", GROUPS, RESOURCES);
