use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateCentralizationRuleForOrganization,
            CreateDatasetIntegration,
            CreateS3TableIntegration,
            CreateTelemetryPipeline,
            CreateConnector,
            CreateTelemetryRule,
            CreateTelemetryRuleForOrganization,
            DeleteCentralizationRuleForOrganization,
            DeleteDatasetIntegration,
            DeleteConnector,
            DeleteS3TableIntegration,
            DeleteTelemetryPipeline,
            DeleteTelemetryRule,
            DeleteTelemetryRuleForOrganization,
            PutConnectorTelemetryManifest,
            StartTelemetryEnrichment,
            StartTelemetryEvaluation,
            StartTelemetryEvaluationForOrganization,
            StartTelemetryPipelineRefresh,
            StartThirdPartyTelemetryEnrichment,
            StopTelemetryEnrichment,
            StopTelemetryEvaluation,
            StopTelemetryEvaluationForOrganization,
            StopThirdPartyTelemetryEnrichment,
            TagResource,
            UntagResource,
            UpdateCentralizationRuleForOrganization,
            UpdateDatasetIntegration,
            UpdateTelemetryPipeline,
            UpdateTelemetryRule,
            UpdateTelemetryRuleForOrganization
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        ops![
            GetCentralizationRuleForOrganization,
            GetTelemetryRule,
            GetTelemetryRuleForOrganization
        ],
        "RuleIdentifier",
    ),
    Group::context(ops![GetDatasetIntegration, GetS3TableIntegration], "Arn"),
    Group::summary(ops![
        GetTelemetryEnrichmentStatus,
        GetTelemetryEvaluationStatus,
        GetTelemetryEvaluationStatusForOrganization,
        ListResourceTelemetry,
        ListResourceTelemetryForOrganization
    ]),
    Group::context(ops![GetTelemetryPipeline], "PipelineIdentifier"),
    Group::context(ops![ListTagsForResource], "ResourceARN"),
    Group::context(ops![TestTelemetryPipeline], "Records, Configuration"),
    Group::context(
        ops![ValidateTelemetryPipelineConfiguration],
        "Configuration",
    ),
    Group::defer(
        ops![
            GetConnector,
            GetConnectorTelemetryManifest,
            GetConnectorTelemetrySetup,
            GetThirdPartyTelemetryEnrichment,
            ListConnectors,
            ListResourcesByConnector,
            ListThirdPartyTelemetryEnrichments
        ],
        "Connector or third-party enrichment identifiers and response contents are not approved for inventory persistence.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListCentralizationRulesForOrganization",
        "CentralizationRuleSummaries",
        Id::Arn("RuleArn"),
        Some(("NextToken", "NextToken")),
        &[
            "RuleArn",
            "RuleName",
            "CreatorAccountId",
            "CreatedRegion",
            "TagPropagationStatus",
            "ContextGraphStatus",
            "DestinationAccountId",
            "DestinationRegion",
        ],
        None,
    ),
    Resource::regional_inventory(
        "ListTelemetryRules",
        "TelemetryRuleSummaries",
        Id::Arn("RuleArn"),
        Some(("NextToken", "NextToken")),
        &["RuleArn", "RuleName", "ResourceType", "TelemetryType"],
        None,
    ),
    Resource::regional_inventory(
        "ListTelemetryRulesForOrganization",
        "TelemetryRuleSummaries",
        Id::Arn("RuleArn"),
        Some(("NextToken", "NextToken")),
        &["RuleArn", "RuleName", "ResourceType", "TelemetryType"],
        None,
    ),
    Resource::regional_inventory(
        "ListTelemetryPipelines",
        "PipelineSummaries",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Name", "Status"],
        Some("Tags"),
    ),
    Resource::regional_inventory(
        "ListS3TableIntegrations",
        "IntegrationSummaries",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Status"],
        None,
    ),
    Resource::regional_inventory(
        "ListDatasetIntegrations",
        "DatasetIntegrationSummaries",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "RoleArn"],
        None,
    ),
];

define_overlay!("observabilityadmin", GROUPS, RESOURCES);
