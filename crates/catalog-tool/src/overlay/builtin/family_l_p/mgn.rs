use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        ArchiveApplication, ArchiveWave, AssociateApplications, AssociateSourceServers,
        ChangeServerLifeCycleState, CreateApplication, CreateConnector,
        CreateLaunchConfigurationTemplate, CreateNetworkMigrationDefinition,
        CreateRemoteSourceAction, CreateReplicationConfigurationTemplate, CreateWave,
        DeleteApplication, DeleteConnector, DeleteJob, DeleteLaunchConfigurationTemplate,
        DeleteNetworkMigrationDefinition, DeleteRemoteSourceAction,
        DeleteReplicationConfigurationTemplate, DeleteSourceServer, DeleteVcenterClient, DeleteWave,
        DisassociateApplications, DisassociateSourceServers, DisconnectFromService, FinalizeCutover,
        InitializeService, PauseReplication, PutSourceServerAction, PutTemplateAction,
        RemoveSourceServerAction, RemoveTemplateAction, ResumeReplication, RetryDataReplication,
        StartCutover, StartExport, StartImport, StartImportFileEnrichment,
        StartNetworkMigrationAnalysis, StartNetworkMigrationCodeGeneration,
        StartNetworkMigrationDeployment, StartNetworkMigrationMapping,
        StartNetworkMigrationMappingUpdate, StartRemoteSourceActionJob, StartReplication, StartTest,
        StopReplication, TagResource, TerminateTargetInstances, UntagResource, UpdateApplication,
        UpdateConnector, UpdateLaunchConfiguration, UpdateLaunchConfigurationDefaults,
        UpdateLaunchConfigurationTemplate, UpdateNetworkMigrationDefinition,
        UpdateNetworkMigrationMapperSegment, UpdateRemoteSourceAction,
        UpdateReplicationConfiguration, UpdateReplicationConfigurationTemplate, UpdateSourceServer,
        UpdateSourceServerReplicationType, UpdateWave,
    ],
    context("jobID") => [DescribeJobLogItems],
    summary => [
        DescribeJobs, ListExports, ListImportFileEnrichments, ListImports, ListManagedAccounts,
        ListNetworkMigrationDefinitions,
    ],
    context("sourceServerID") => [
        GetLaunchConfiguration, GetReplicationConfiguration, ListSourceServerActions,
        MarkAsArchived,
    ],
    context("networkMigrationDefinitionID") => [
        GetNetworkMigrationDefinition, ListNetworkMigrationExecutions,
    ],
    context("networkMigrationDefinitionID, networkMigrationExecutionID, segmentID, constructID") => [
        GetNetworkMigrationMapperSegmentConstruct,
    ],
    context("exportID") => [ListExportErrors],
    context("importID") => [ListImportErrors],
    context("networkMigrationExecutionID, networkMigrationDefinitionID") => [
        ListNetworkMigrationAnalyses, ListNetworkMigrationAnalysisResults,
        ListNetworkMigrationCodeGenerationSegments, ListNetworkMigrationCodeGenerations,
        ListNetworkMigrationDeployedStacks, ListNetworkMigrationDeployments,
        ListNetworkMigrationMapperSegments, ListNetworkMigrationMappingUpdates,
        ListNetworkMigrationMappings,
    ],
    context("networkMigrationExecutionID, networkMigrationDefinitionID, segmentID") => [
        ListNetworkMigrationMapperSegmentConstructs,
    ],
    context("resourceArn") => [ListTagsForResource],
    context("launchConfigurationTemplateID") => [ListTemplateActions],
    context("applicationID") => [UnarchiveApplication],
    context("waveID") => [UnarchiveWave],
    defer("Returns multiple configuration structures without a unique inventory item identity.") => [
        GetLaunchConfigurationDefaults,
    ],
    defer("No ARN member or modeled identifiers provide a reviewed inventory identity.") => [
        ListNetworkMigrationInsights,
    ],
    defer("No ARN member or modeled identifiers provide a reviewed inventory identity.") => [
        ListRemoteSourceActionInvocationResults, ListRemoteSourceActionInvocations,
    ],
    defer("Output contains secret-bearing remote-source action data.") => [
        ListRemoteSourceActionJobs, ListRemoteSourceActions,
    ],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "DescribeSourceServers", "items", Id::Arn("arn"), LowerNext,
        &["arn", "sourceServerID", "replicationType", "vcenterClientID", "applicationID", "userProvidedID"], tags: "tags"),
    inventory!(Region "DescribeReplicationConfigurationTemplates", "items", Id::Arn("arn"), LowerNext,
        &[
            "arn", "replicationConfigurationTemplateID", "stagingAreaSubnetId",
            "replicationServerInstanceType", "defaultLargeStagingDiskType", "ebsEncryptionKeyArn",
        ], tags: "tags"),
    inventory!(Region "DescribeLaunchConfigurationTemplates", "items", Id::Arn("arn"), LowerNext,
        &["arn", "launchConfigurationTemplateID", "mapAutoTaggingMpeID", "ec2LaunchTemplateID"], tags: "tags"),
    inventory!(Region "DescribeVcenterClients", "items", Id::Arn("arn"), LowerNext,
        &["arn", "vcenterClientID", "hostname", "vcenterUUID", "datacenterName"], tags: "tags"),
    inventory!(Region "ListApplications", "items", Id::Arn("arn"), LowerNext,
        &["arn", "applicationID", "name", "waveID"], tags: "tags"),
    inventory!(Region "ListConnectors", "items", Id::Arn("arn"), LowerNext,
        &["arn", "connectorID", "name", "ssmInstanceID"], tags: "tags"),
    inventory!(Region "ListWaves", "items", Id::Arn("arn"), LowerNext,
        &["arn", "waveID", "name"], tags: "tags"),
];

define_overlay!("mgn", GROUPS, RESOURCES);
