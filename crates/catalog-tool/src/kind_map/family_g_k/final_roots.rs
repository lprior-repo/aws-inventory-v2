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
