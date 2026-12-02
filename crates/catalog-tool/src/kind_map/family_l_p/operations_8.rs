use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "observabilityadmin" => {
        "ListCentralizationRulesForOrganization" => "AWS::ObservabilityAdmin::OrganizationCentralizationRule",
        "ListTelemetryRules" => "AWS::ObservabilityAdmin::TelemetryRule",
        "ListTelemetryRulesForOrganization" => "AWS::ObservabilityAdmin::OrganizationTelemetryRule",
        "ListTelemetryPipelines" => "AWS::ObservabilityAdmin::TelemetryPipelines",
        "ListS3TableIntegrations" => "AWS::ObservabilityAdmin::S3TableIntegration",
        "ListDatasetIntegrations" => "AWS::ObservabilityAdmin::DatasetIntegration",
    },
    "odb" => {
        "ListCloudAutonomousVmClusters" => "AWS::ODB::CloudAutonomousVmCluster",
        "ListCloudExadataInfrastructures" => "AWS::ODB::CloudExadataInfrastructure",
        "ListCloudVmClusters" => "AWS::ODB::CloudVmCluster",
        "ListOdbNetworks" => "AWS::ODB::OdbNetwork",
        "ListOdbPeeringConnections" => "AWS::ODB::OdbPeeringConnection",
        "ListAutonomousDatabases" => "AWS::ApiOnly::OracleAutonomousDatabase",
        "ListExadbVmClusters" => "AWS::ApiOnly::OracleExadbVmCluster",
        "ListExascaleDbStorageVaults" => "AWS::ApiOnly::OracleExascaleStorageVault",
    },
    "omics" => {
        "ListAnnotationStores" => "AWS::Omics::AnnotationStore",
        "ListReferenceStores" => "AWS::Omics::ReferenceStore",
        "ListSequenceStores" => "AWS::Omics::SequenceStore",
        "ListVariantStores" => "AWS::Omics::VariantStore",
        "ListWorkflows" => "AWS::Omics::Workflow",
        "ListRunGroups" => "AWS::Omics::RunGroup",
    },
];
