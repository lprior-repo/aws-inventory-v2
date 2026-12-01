use crate::kind_map::source::operation;
use crate::kind_map::{
    ApiOnlyMapping, CfnMapping, OperationMapping, RelationMapping, RelationPath, RelationSource,
    RelationTarget,
};

pub(super) const CFN: &[CfnMapping<'static>] = &[
    CfnMapping::canonical("AWS::GameLift::Script"),
    CfnMapping::canonical("AWS::GameLift::Location"),
    CfnMapping::canonical("AWS::ImageBuilder::Component"),
    CfnMapping::canonical("AWS::ImageBuilder::Workflow"),
    CfnMapping::canonical("AWS::Glue::Blueprint"),
    CfnMapping::canonical("AWS::Glue::DevEndpoint"),
    CfnMapping::canonical("AWS::Glue::MLTransform"),
    CfnMapping::canonical("AWS::Glue::Trigger"),
    CfnMapping::canonical("AWS::Glue::DataQualityRuleset"),
    CfnMapping::canonical("AWS::Glue::UsageProfile"),
    CfnMapping::canonical("AWS::Glue::SecurityConfiguration"),
    CfnMapping::canonical("AWS::InspectorV2::Connector"),
    CfnMapping::canonical("AWS::Invoicing::ProcurementPortalPreference"),
];

pub(super) const API_ONLY: &[ApiOnlyMapping<'static>] = &[
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ImageBuilderComponentSemanticVersion",
        reason: "A three-node semantic-version ARN represents a version family, not the four-node build ARN of CFN Component.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ImageBuilderImageSemanticVersion",
        reason: "A three-node semantic-version ARN represents a version family, not the four-node build ARN of CFN Image.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ImageBuilderWorkflowSemanticVersion",
        reason: "A three-node semantic-version ARN represents a version family, not the four-node build ARN of CFN Workflow.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GlacierProvisionedCapacity",
        reason: "Existing account provisioned-capacity ID and reservation dates have no pinned CFN resource type; listing does not purchase capacity.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::Inspector2ConnectorScanConfiguration",
        reason: "Inspector scan durations associated with one AWS Config connector ARN are distinct from the Inspector Connector resource; no pinned CFN type exists.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GlobalAcceleratorCustomRoutingPortMapping",
        reason: "A custom-routing port mapping is account-owned endpoint port configuration distinct from its endpoint group; the pinned CFN registry has no port-mapping resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GlueDataQualityEvaluationConfig",
        reason: "A Glue data-quality evaluation configuration is account-owned evaluation setup distinct from its ruleset; the pinned CFN registry has no evaluation-config type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GlueGlossary",
        reason: "A Glue business glossary is an account-owned catalog resource without a corresponding pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GlueGlossaryTerm",
        reason: "A Glue glossary term is an account-owned child catalog resource distinct from its glossary; the pinned CFN registry has no glossary-term type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GlueSchemaVersion",
        reason: "A Glue schema version is a versioned schema-registry resource distinct from the unversioned CFN Schema; the pinned CFN registry has no schema-version type.",
    },
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = &[
    operation("gamelift", "ListScripts", "AWS::GameLift::Script"),
    operation("gamelift", "ListLocations", "AWS::GameLift::Location"),
    operation(
        "imagebuilder",
        "ListComponentBuildVersions",
        "AWS::ImageBuilder::Component",
    ),
    operation(
        "imagebuilder",
        "ListWorkflowBuildVersions",
        "AWS::ImageBuilder::Workflow",
    ),
    operation(
        "imagebuilder",
        "ListComponents",
        "AWS::ApiOnly::ImageBuilderComponentSemanticVersion",
    ),
    operation(
        "imagebuilder",
        "ListImages",
        "AWS::ApiOnly::ImageBuilderImageSemanticVersion",
    ),
    operation(
        "imagebuilder",
        "ListWorkflows",
        "AWS::ApiOnly::ImageBuilderWorkflowSemanticVersion",
    ),
    operation("glue", "ListBlueprints", "AWS::Glue::Blueprint"),
    operation("glue", "ListDevEndpoints", "AWS::Glue::DevEndpoint"),
    operation("glue", "ListMLTransforms", "AWS::Glue::MLTransform"),
    operation("glue", "ListTriggers", "AWS::Glue::Trigger"),
    operation(
        "glue",
        "ListDataQualityRulesets",
        "AWS::Glue::DataQualityRuleset",
    ),
    operation("glue", "ListUsageProfiles", "AWS::Glue::UsageProfile"),
    operation(
        "glue",
        "GetSecurityConfigurations",
        "AWS::Glue::SecurityConfiguration",
    ),
    operation(
        "glacier",
        "ListProvisionedCapacity",
        "AWS::ApiOnly::GlacierProvisionedCapacity",
    ),
    operation(
        "inspector2",
        "ListConnectors",
        "AWS::InspectorV2::Connector",
    ),
    operation(
        "inspector2",
        "ListConnectorScanConfigurations",
        "AWS::ApiOnly::Inspector2ConnectorScanConfiguration",
    ),
    operation(
        "invoicing",
        "ListProcurementPortalPreferences",
        "AWS::Invoicing::ProcurementPortalPreference",
    ),
    operation(
        "global-accelerator",
        "ListCustomRoutingPortMappings",
        "AWS::ApiOnly::GlobalAcceleratorCustomRoutingPortMapping",
    ),
    operation("glue", "GetTriggers", "AWS::Glue::Trigger"),
    operation(
        "glue",
        "ListDataQualityEvaluationConfigs",
        "AWS::ApiOnly::GlueDataQualityEvaluationConfig",
    ),
    operation("glue", "ListGlossaries", "AWS::ApiOnly::GlueGlossary"),
    operation(
        "glue",
        "ListGlossaryTerms",
        "AWS::ApiOnly::GlueGlossaryTerm",
    ),
    operation(
        "glue",
        "ListSchemaVersions",
        "AWS::ApiOnly::GlueSchemaVersion",
    ),
];

pub(super) const RELATIONS: &[RelationMapping<'static>] = &[RelationMapping {
    source_kind: "AWS::InspectorV2::Connector",
    source: RelationSource::SelectedOutput(RelationPath::Fields("awsConfigConnectorArn")),
    target_kind: "AWS::ApiOnly::Inspector2ConnectorScanConfiguration",
    target: RelationTarget::SelectedOutput(RelationPath::Fields("awsConfigConnectorArn")),
    relation: "USES_SCAN_CONFIGURATION",
    scope: "account_region",
    guard: None,
}];
