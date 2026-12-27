use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{ApiOnlyMapping, CfnMapping, OperationMapping, RelationMapping};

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

pub(super) const API_ONLY: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::ImageBuilderComponentSemanticVersion" => "A three-node semantic-version ARN represents a version family, not the four-node build ARN of CFN Component.",
    "AWS::ApiOnly::ImageBuilderImageSemanticVersion" => "A three-node semantic-version ARN represents a version family, not the four-node build ARN of CFN Image.",
    "AWS::ApiOnly::ImageBuilderWorkflowSemanticVersion" => "A three-node semantic-version ARN represents a version family, not the four-node build ARN of CFN Workflow.",
    "AWS::ApiOnly::GlacierProvisionedCapacity" => "Existing account provisioned-capacity ID and reservation dates have no pinned CFN resource type; listing does not purchase capacity.",
    "AWS::ApiOnly::Inspector2ConnectorScanConfiguration" => "Inspector scan durations associated with one AWS Config connector ARN are distinct from the Inspector Connector resource; no pinned CFN type exists.",
    "AWS::ApiOnly::GlobalAcceleratorCustomRoutingPortMapping" => "A custom-routing port mapping is account-owned endpoint port configuration distinct from its endpoint group; the pinned CFN registry has no port-mapping resource type.",
    "AWS::ApiOnly::GlueDataQualityEvaluationConfig" => "A Glue data-quality evaluation configuration is account-owned evaluation setup distinct from its ruleset; the pinned CFN registry has no evaluation-config type.",
    "AWS::ApiOnly::GlueGlossary" => "A Glue business glossary is an account-owned catalog resource without a corresponding pinned CFN type.",
    "AWS::ApiOnly::GlueGlossaryTerm" => "A Glue glossary term is an account-owned child catalog resource distinct from its glossary; the pinned CFN registry has no glossary-term type.",
    "AWS::ApiOnly::GlueSchemaVersion" => "A Glue schema version is a versioned schema-registry resource distinct from the unversioned CFN Schema; the pinned CFN registry has no schema-version type.",
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "gamelift" => {
        "ListScripts" => "AWS::GameLift::Script",
        "ListLocations" => "AWS::GameLift::Location",
    },
    "imagebuilder" => {
        "ListComponentBuildVersions" => "AWS::ImageBuilder::Component",
        "ListWorkflowBuildVersions" => "AWS::ImageBuilder::Workflow",
        "ListComponents" => "AWS::ApiOnly::ImageBuilderComponentSemanticVersion",
        "ListImages" => "AWS::ApiOnly::ImageBuilderImageSemanticVersion",
        "ListWorkflows" => "AWS::ApiOnly::ImageBuilderWorkflowSemanticVersion",
    },
    "glue" => {
        "ListBlueprints" => "AWS::Glue::Blueprint",
        "ListDevEndpoints" => "AWS::Glue::DevEndpoint",
        "ListMLTransforms" => "AWS::Glue::MLTransform",
        "ListTriggers" => "AWS::Glue::Trigger",
        "ListDataQualityRulesets" => "AWS::Glue::DataQualityRuleset",
        "ListUsageProfiles" => "AWS::Glue::UsageProfile",
        "GetSecurityConfigurations" => "AWS::Glue::SecurityConfiguration",
    },
    "glacier" => {
        "ListProvisionedCapacity" => "AWS::ApiOnly::GlacierProvisionedCapacity",
    },
    "inspector2" => {
        "ListConnectors" => "AWS::InspectorV2::Connector",
        "ListConnectorScanConfigurations" => "AWS::ApiOnly::Inspector2ConnectorScanConfiguration",
    },
    "invoicing" => {
        "ListProcurementPortalPreferences" => "AWS::Invoicing::ProcurementPortalPreference",
    },
    "global-accelerator" => {
        "ListCustomRoutingPortMappings" => "AWS::ApiOnly::GlobalAcceleratorCustomRoutingPortMapping",
    },
    "glue" => {
        "GetTriggers" => "AWS::Glue::Trigger",
        "ListDataQualityEvaluationConfigs" => "AWS::ApiOnly::GlueDataQualityEvaluationConfig",
        "ListGlossaries" => "AWS::ApiOnly::GlueGlossary",
        "ListGlossaryTerms" => "AWS::ApiOnly::GlueGlossaryTerm",
        "ListSchemaVersions" => "AWS::ApiOnly::GlueSchemaVersion",
    },
];

pub(super) const RELATIONS: &[RelationMapping<'static>] = relation_rows![selected_account_region => "AWS::InspectorV2::Connector" => "awsConfigConnectorArn" => "AWS::ApiOnly::Inspector2ConnectorScanConfiguration" => "awsConfigConnectorArn" => "USES_SCAN_CONFIGURATION",];
