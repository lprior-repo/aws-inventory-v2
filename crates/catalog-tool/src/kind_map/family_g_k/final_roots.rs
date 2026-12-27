use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{ApiOnlyMapping, CfnMapping, OperationMapping, RelationMapping};

pub(super) const CFN: &[CfnMapping<'static>] = crate::kind_map::source::canonical_rows![
    GameLift => [Script, Location],
    ImageBuilder => [Component, Workflow],
    Glue => [Blueprint, DevEndpoint, MLTransform, Trigger, DataQualityRuleset, UsageProfile,
        SecurityConfiguration],
    InspectorV2 => [Connector],
    Invoicing => [ProcurementPortalPreference],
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
        GameLift::Script => [ListScripts],
        GameLift::Location => [ListLocations],
    },
    "imagebuilder" => {
        ImageBuilder::Component => [ListComponentBuildVersions],
        ImageBuilder::Workflow => [ListWorkflowBuildVersions],
        ApiOnly::ImageBuilderComponentSemanticVersion => [ListComponents],
        ApiOnly::ImageBuilderImageSemanticVersion => [ListImages],
        ApiOnly::ImageBuilderWorkflowSemanticVersion => [ListWorkflows],
    },
    "glue" => {
        Glue::Blueprint => [ListBlueprints],
        Glue::DevEndpoint => [ListDevEndpoints],
        Glue::MLTransform => [ListMLTransforms],
        Glue::Trigger => [ListTriggers],
        Glue::DataQualityRuleset => [ListDataQualityRulesets],
        Glue::UsageProfile => [ListUsageProfiles],
        Glue::SecurityConfiguration => [GetSecurityConfigurations],
    },
    "glacier" => { ApiOnly::GlacierProvisionedCapacity => [ListProvisionedCapacity] },
    "inspector2" => {
        InspectorV2::Connector => [ListConnectors],
        ApiOnly::Inspector2ConnectorScanConfiguration => [ListConnectorScanConfigurations],
    },
    "invoicing" => {
        Invoicing::ProcurementPortalPreference => [ListProcurementPortalPreferences],
    },
    "global-accelerator" => {
        ApiOnly::GlobalAcceleratorCustomRoutingPortMapping => [ListCustomRoutingPortMappings],
    },
    "glue" => {
        Glue::Trigger => [GetTriggers],
        ApiOnly::GlueDataQualityEvaluationConfig => [ListDataQualityEvaluationConfigs],
        ApiOnly::GlueGlossary => [ListGlossaries],
        ApiOnly::GlueGlossaryTerm => [ListGlossaryTerms],
        ApiOnly::GlueSchemaVersion => [ListSchemaVersions],
    },
];

pub(super) const RELATIONS: &[RelationMapping<'static>] = relation_rows![selected_account_region => "AWS::InspectorV2::Connector" => "awsConfigConnectorArn" => "AWS::ApiOnly::Inspector2ConnectorScanConfiguration" => "awsConfigConnectorArn" => "USES_SCAN_CONFIGURATION",];
