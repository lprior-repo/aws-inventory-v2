use super::policy;
use crate::overlay::{
    Identity, IdentityField, MemberPath, NameError, OperationOverlay, ServiceOverlay,
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        policy::regional_query(
            "ListCrawlers",
            "CrawlerNames",
            policy::key("$")?,
            policy::NEXT,
            &["$"],
        )?,
        policy::regional_query(
            "ListJobs",
            "JobNames",
            policy::key("$")?,
            policy::NEXT,
            &["$"],
        )?,
        policy::regional_arn_query("ListRegistries", "Registries", "RegistryArn", policy::NEXT)?,
        policy::regional_arn_query("ListSchemas", "Schemas", "SchemaArn", policy::NEXT)?,
        policy::regional_query(
            "ListWorkflows",
            "Workflows",
            policy::key("$")?,
            policy::NEXT,
            &["$"],
        )?,
        policy::regional_query(
            "ListBlueprints",
            "Blueprints",
            policy::template("arn:{partition}:glue:{region}:{account}:blueprint/{$}")?,
            policy::NEXT,
            &["$"],
        )?,
        capped_query("ListDevEndpoints", "DevEndpointNames", "$", &["$"], 200)?,
        policy::regional_query(
            "ListMLTransforms",
            "TransformIds",
            policy::key("$")?,
            policy::NEXT,
            &["$"],
        )?,
        policy::regional_query(
            "ListDataQualityRulesets",
            "Rulesets",
            policy::key("Name")?,
            policy::NEXT,
            &["Name", "TargetTable"],
        )?,
        capped_query("ListUsageProfiles", "Profiles", "Name", &["Name"], 25)?,
        capped_query(
            "GetSecurityConfigurations",
            "SecurityConfigurations",
            "Name",
            &["Name", "EncryptionConfiguration"],
            200,
        )?,
        policy::regional_query(
            "GetDatabases",
            "DatabaseList",
            policy::key("Name")?,
            policy::NEXT,
            &["Name"],
        )?,
        policy::regional_arn_query(
            "DescribeIntegrations",
            "Integrations",
            "IntegrationArn",
            Some(("Marker", "Marker")),
        )?,
        policy::regional_query(
            "ListDataQualityEvaluationConfigs",
            "DataQualityEvaluationConfigs",
            evaluation_config_identity()?,
            policy::NEXT,
            &[
                "Name",
                "Level",
                "EvaluationRunMode",
                "CreatedOn",
                "LastModifiedOn",
                "RulesetName",
                "ManagedRulesetName",
                "PauseRuns",
            ],
        )?,
        policy::regional_query(
            "ListGlossaries",
            "Items",
            policy::key("Id")?,
            policy::NEXT,
            &["Id", "Name", "CreatedAt", "UpdatedAt"],
        )?,
        (
            "ListGlossaryTerms",
            policy::query(
                policy::bind(
                    policy::enumerate("Items", policy::key("Id")?, policy::NEXT)?,
                    "GlossaryIdentifier",
                    "ListGlossaries",
                    "Id",
                )?,
                &["Id", "Name", "CreatedAt", "UpdatedAt"],
            )?,
        ),
        (
            "ListSchemaVersions",
            policy::query(
                policy::bind(
                    policy::enumerate("Schemas", policy::key("SchemaVersionId")?, policy::NEXT)?,
                    "SchemaId.SchemaArn",
                    "ListSchemas",
                    "SchemaArn",
                )?,
                &[
                    "SchemaArn",
                    "SchemaVersionId",
                    "VersionNumber",
                    "Status",
                    "CreatedTime",
                ],
            )?,
        ),
        policy::regional_query(
            "GetTriggers",
            "Triggers",
            policy::key("Name")?,
            policy::NEXT,
            &["Name", "Type", "State", "Schedule", "WorkflowName"],
        )?,
    ];
    policy::finish(
        "glue",
        approved,
        DEFERRED,
        "Deferrals: ListTriggers returns trigger names only, duplicating the Name identity that GetTriggers already owns for AWS::Glue::Trigger; DescribeEntity requires ConnectionName/EntityName and GetConnections is denied for secret-bearing connection properties; GetJobRuns and GetWorkflowRuns are execution history (their names can bind from ListJobs/ListWorkflows); GetPartitionIndexes requires TableName from deferred content-bearing GetTables; GetResourcePolicies returns policy documents, not independent inventory resources. ListAssetTypes, ListConnectionTypes and ListFormTypes are AWS-managed reference catalogs. ListDataQualityResultsV2 is evaluation-result history; ListMaterializedViewRefreshTaskRuns requires account-specific CatalogId and returns refresh history rather than resources. ListEntities exposes external connector entities; ListIterableForms requires an asset and user-chosen form name with no complete callable binding; ListTableOptimizerRuns requires account-specific CatalogId plus unbound DatabaseName/TableName/Type and returns run history. SearchAssets is a catalog search response, not a stable resource enumeration. Approved triggers, evaluation configs, glossaries, glossary terms, and schema-version metadata exclude free-text arguments and schema content.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Content, CONTENT),
            (policy::DenyReason::Secret, SECRET),
        ],
    )
}

// Glue rejects the larger MaxResults values advertised by the pinned model.
fn capped_query(
    name: &'static str,
    items: &str,
    key: &str,
    members: &[&str],
    max: i64,
) -> Result<(&'static str, OperationOverlay), NameError> {
    let (name, mut plan) =
        policy::regional_query(name, items, policy::key(key)?, policy::NEXT, members)?;
    plan.page_size = Some(max);
    Ok((name, plan))
}

fn evaluation_config_identity() -> Result<Identity, NameError> {
    Ok(Identity::CorrelatedKey(vec![
        IdentityField::Selected(MemberPath::new("Level")?),
        IdentityField::Selected(MemberPath::new("Name")?),
    ]))
}

const DEFERRED: &[&str] = ops![
    BatchGetBlueprints BatchGetCrawlers BatchGetCustomEntityTypes BatchGetDataQualityResult BatchGetDataQualityResultV2 BatchGetDataQualityRulesetEvaluationRun
    BatchGetDevEndpoints BatchGetPartition BatchGetTableOptimizer BatchGetTriggers BatchGetWorkflows CheckSchemaVersionValidity
    DescribeConnectionType DescribeEntity DescribeInboundIntegrations GetAssetType GetBlueprintRuns GetCatalog
    GetCatalogDiscovery GetCatalogImportStatus GetCatalogs GetClassifier GetClassifiers GetColumnStatisticsForPartition
    GetColumnStatisticsForTable GetColumnStatisticsTaskRun GetColumnStatisticsTaskRuns GetColumnStatisticsTaskSettings GetCrawler GetCrawlerMetrics
    GetCrawlers GetCustomEntityType GetDashboardUrl GetDataCatalogEncryptionSettings GetDataCatalogExportConfiguration GetDataQualityEvaluationConfig
    GetDataQualityModel GetDataQualityModelResult GetDataQualityResultV2 GetDataQualityRuleRecommendationRun GetDataQualityRuleset GetDataQualityRulesetEvaluationRun
    GetDatabase GetDataflowGraph GetDevEndpoint GetDevEndpoints GetEntityRecords GetFormType
    GetGlossary GetGlossaryTerm GetGlueIdentityCenterConfiguration GetIntegrationResourceProperty GetIntegrationTableProperties GetJobBookmark
    GetJobRun GetJobRuns GetLineageNode GetJobUpgradeAnalysis GetMLTaskRun GetMLTaskRuns
    GetMLTransform GetMLTransforms GetMapping GetMaterializedViewRefreshTaskRun GetPartition GetPartitionIndexes
    GetPartitions GetPlan GetRegistry GetResourcePolicy GetResourcePolicies GetSchema
    GetSchemaByDefinition GetSecurityConfiguration GetSession GetSystemLogsForJobRun GetSystemLogsForSession GetSystemTable
    GetTableOptimizer GetTags GetTrigger GetUnfilteredPartitionMetadata GetUnfilteredPartitionsMetadata GetUnfilteredTableMetadata
    GetUsageProfile GetWorkflow GetWorkflowRun GetWorkflowRunProperties GetWorkflowRuns ListAssetTypes
    ListColumnStatisticsTaskRuns ListConnectionTypes ListCrawls ListCustomEntityTypes ListDataQualityResults ListDataQualityResultsV2
    ListDataQualityRuleRecommendationRuns ListDataQualityRulesetEvaluationRuns ListDataQualityStatisticAnnotations ListDataQualityStatistics ListEntities ListFormTypes
    ListIntegrationResourceProperties ListIntegrationTableProperties ListIterableForms ListMaterializedViewRefreshTaskRuns ListSessions ListTableOptimizerRuns
    ListTriggers QuerySchemaVersionMetadata SearchAssets
];

const MUTATING: &[&str] = ops![
    AssociateGlossaryTerms BatchCreatePartition BatchDeleteConnection BatchDeletePartition BatchDeleteTable BatchDeleteTableVersion
    BatchPutDataQualityStatisticAnnotation BatchStopJobRun BatchUpdatePartition CancelDataQualityRuleRecommendationRun CancelDataQualityRulesetEvaluationRun CancelMLTaskRun
    CancelStatement CreateBlueprint CreateCatalog CreateClassifier CreateColumnStatisticsTaskSettings CreateConnection
    CreateCrawler CreateCustomEntityType CreateDataQualityEvaluationConfig CreateDataQualityRuleset CreateDatabase CreateDevEndpoint
    CreateGlossary CreateGlossaryTerm CreateGlueIdentityCenterConfiguration CreateIntegration CreateIntegrationResourceProperty CreateIntegrationTableProperties
    CreateJob CreateMLTransform CreatePartition CreatePartitionIndex CreateRegistry CreateSchema
    CreateScript CreateSecurityConfiguration CreateSession CreateTable CreateTableOptimizer CreateTrigger
    CreateUsageProfile CreateUserDefinedFunction CreateWorkflow DeleteAsset DeleteAttachment DeleteBlueprint
    DeleteCatalog DeleteClassifier DeleteColumnStatisticsForPartition DeleteColumnStatisticsForTable DeleteColumnStatisticsTaskSettings DeleteConnection
    DeleteConnectionType DeleteCrawler DeleteCustomEntityType DeleteDataQualityEvaluationConfig DeleteDataQualityRuleset DeleteDatabase
    DeleteDevEndpoint DeleteFormType DeleteGlossary DeleteGlossaryTerm DeleteGlueIdentityCenterConfiguration DeleteIntegration
    DeleteIntegrationResourceProperty DeleteIntegrationTableProperties DeleteJob DeleteMLTransform DeletePartition DeletePartitionIndex
    DeleteRegistry DeleteResourcePolicy DeleteSchema DeleteSchemaVersions DeleteSecurityConfiguration DeleteSession
    DeleteTable DeleteTableOptimizer DeleteTableVersion DeleteTrigger DeleteUsageProfile DeleteUserDefinedFunction
    DeleteWorkflow DisassociateGlossaryTerms ImportCatalogToGlue ModifyIntegration PostLineageEvent PublishDataQualityResultV2
    PutAsset PutAttachment PutCatalogDiscovery PutDataCatalogEncryptionSettings PutDataCatalogExportConfiguration PutDataQualityProfileAnnotation
    PutFormType PutResourcePolicy PutSchemaVersionMetadata PutWorkflowRunProperties RegisterConnectionType RegisterSchemaVersion
    RemoveSchemaVersionMetadata ResetJobBookmark ResumeWorkflowRun RunStatement StartBlueprintRun StartColumnStatisticsTaskRun
    StartColumnStatisticsTaskRunSchedule StartCrawler StartCrawlerSchedule StartDataQualityRuleRecommendationRun StartDataQualityRulesetEvaluationRun StartExportLabelsTaskRun
    StartImportLabelsTaskRun StartJobRun StartJobUpgradeAnalysis StartMLEvaluationTaskRun StartMLLabelingSetGenerationTaskRun StartMaterializedViewRefreshTaskRun
    StartTrigger StartWorkflowRun StopColumnStatisticsTaskRun StopColumnStatisticsTaskRunSchedule StopCrawler StopCrawlerSchedule
    StopJobUpgradeAnalysis StopMaterializedViewRefreshTaskRun StopSession StopTrigger StopWorkflowRun TagResource
    TestConnection UntagResource UpdateAsset UpdateBlueprint UpdateCatalog UpdateClassifier
    UpdateColumnStatisticsForPartition UpdateColumnStatisticsForTable UpdateColumnStatisticsTaskSettings UpdateConnection UpdateCrawler UpdateCrawlerSchedule
    UpdateDataQualityEvaluationConfig UpdateDataQualityRuleset UpdateDatabase UpdateDevEndpoint UpdateGlossary UpdateGlossaryTerm
    UpdateGlueIdentityCenterConfiguration UpdateIntegrationResourceProperty UpdateIntegrationTableProperties UpdateJob UpdateJobFromSourceControl UpdateMLTransform
    UpdatePartition UpdateRegistry UpdateSchema UpdateSourceControlFromJob UpdateSystemTable UpdateTable
    UpdateTableOptimizer UpdateTrigger UpdateUsageProfile UpdateUserDefinedFunction UpdateWorkflow
];

const CONTENT: &[&str] = ops![
    BatchGetIterableForms GetAsset GetBlueprint GetBlueprintRun GetDataQualityResult GetSchemaVersion
    GetSchemaVersionsDiff GetStatement GetTable GetTableVersion GetTableVersions GetTables
    GetUserDefinedFunction GetUserDefinedFunctions ListStatements SearchTables
];

const SECRET: &[&str] = ops![
    BatchGetJobs GetConnection GetConnections GetJob GetJobs GetSessionEndpoint
];
