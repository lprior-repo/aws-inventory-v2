use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "observabilityadmin",
        "ListCentralizationRulesForOrganization",
        "AWS::ObservabilityAdmin::OrganizationCentralizationRule",
    ),
    operation(
        "observabilityadmin",
        "ListTelemetryRules",
        "AWS::ObservabilityAdmin::TelemetryRule",
    ),
    operation(
        "observabilityadmin",
        "ListTelemetryRulesForOrganization",
        "AWS::ObservabilityAdmin::OrganizationTelemetryRule",
    ),
    operation(
        "observabilityadmin",
        "ListTelemetryPipelines",
        "AWS::ObservabilityAdmin::TelemetryPipelines",
    ),
    operation(
        "observabilityadmin",
        "ListS3TableIntegrations",
        "AWS::ObservabilityAdmin::S3TableIntegration",
    ),
    operation(
        "observabilityadmin",
        "ListDatasetIntegrations",
        "AWS::ObservabilityAdmin::DatasetIntegration",
    ),
    operation(
        "odb",
        "ListCloudAutonomousVmClusters",
        "AWS::ODB::CloudAutonomousVmCluster",
    ),
    operation(
        "odb",
        "ListCloudExadataInfrastructures",
        "AWS::ODB::CloudExadataInfrastructure",
    ),
    operation("odb", "ListCloudVmClusters", "AWS::ODB::CloudVmCluster"),
    operation("odb", "ListOdbNetworks", "AWS::ODB::OdbNetwork"),
    operation(
        "odb",
        "ListOdbPeeringConnections",
        "AWS::ODB::OdbPeeringConnection",
    ),
    operation(
        "odb",
        "ListAutonomousDatabases",
        "AWS::ApiOnly::OracleAutonomousDatabase",
    ),
    operation(
        "odb",
        "ListExadbVmClusters",
        "AWS::ApiOnly::OracleExadbVmCluster",
    ),
    operation(
        "odb",
        "ListExascaleDbStorageVaults",
        "AWS::ApiOnly::OracleExascaleStorageVault",
    ),
    operation(
        "omics",
        "ListAnnotationStores",
        "AWS::Omics::AnnotationStore",
    ),
    operation("omics", "ListReferenceStores", "AWS::Omics::ReferenceStore"),
    operation("omics", "ListSequenceStores", "AWS::Omics::SequenceStore"),
    operation("omics", "ListVariantStores", "AWS::Omics::VariantStore"),
    operation("omics", "ListWorkflows", "AWS::Omics::Workflow"),
    operation("omics", "ListRunGroups", "AWS::Omics::RunGroup"),
];
