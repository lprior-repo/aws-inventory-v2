use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            BatchCreateCustomVocabularyItem,
            BatchDeleteCustomVocabularyItem,
            BatchUpdateCustomVocabularyItem,
            BuildBotLocale,
            CreateBot,
            CreateBotAlias,
            CreateBotLocale,
            CreateBotReplica,
            CreateBotVersion,
            CreateExport,
            CreateIntent,
            CreateResourcePolicy,
            CreateResourcePolicyStatement,
            CreateSlot,
            CreateSlotType,
            CreateTestSetDiscrepancyReport,
            CreateUploadUrl,
            DeleteBot,
            DeleteBotAlias,
            DeleteBotAnalyzerRecommendation,
            DeleteBotLocale,
            DeleteBotReplica,
            DeleteBotVersion,
            DeleteCustomVocabulary,
            DeleteExport,
            DeleteImport,
            DeleteIntent,
            DeleteResourcePolicy,
            DeleteResourcePolicyStatement,
            DeleteSlot,
            DeleteSlotType,
            DeleteTestSet,
            DeleteUtterances,
            GenerateBotElement,
            StartBotAnalyzer,
            StartBotRecommendation,
            StartBotResourceGeneration,
            StartImport,
            StartTestExecution,
            StartTestSetGeneration,
            StopBotAnalyzer,
            StopBotRecommendation,
            TagResource,
            UntagResource,
            UpdateBot,
            UpdateBotAlias,
            UpdateBotLocale,
            UpdateBotRecommendation,
            UpdateExport,
            UpdateIntent,
            UpdateResourcePolicy,
            UpdateSlot,
            UpdateSlotType,
            UpdateTestSet
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        ops![DescribeBot, ListBotAnalyzerHistory, ListBotReplicas],
        "botId",
    ),
    Group::context(ops![DescribeBotAlias], "botAliasId, botId"),
    Group::context(
        ops![DescribeBotAnalyzerRecommendation],
        "botId, botAnalyzerRequestId",
    ),
    Group::context(
        ops![
            DescribeBotLocale,
            DescribeCustomVocabularyMetadata,
            ListBotRecommendations,
            ListBotResourceGenerations,
            ListCustomVocabularyItems,
            ListIntents,
            ListSlotTypes
        ],
        "botId, botVersion, localeId",
    ),
    Group::context(
        ops![DescribeBotRecommendation, ListRecommendedIntents],
        "botId, botVersion, localeId, botRecommendationId",
    ),
    Group::context(
        ops![
            DescribeBotReplica,
            ListBotAliasReplicas,
            ListBotVersionReplicas
        ],
        "botId, replicaRegion",
    ),
    Group::context(
        ops![DescribeBotResourceGeneration],
        "botId, botVersion, localeId, generationId",
    ),
    Group::context(
        ops![DescribeBotVersion, ListBotLocales],
        "botId, botVersion",
    ),
    Group::context(ops![DescribeExport], "exportId"),
    Group::context(ops![DescribeImport], "importId"),
    Group::context(
        ops![DescribeIntent],
        "intentId, botId, botVersion, localeId",
    ),
    Group::context(ops![DescribeResourcePolicy], "resourceArn"),
    Group::context(
        ops![DescribeSlot],
        "slotId, botId, botVersion, localeId, intentId",
    ),
    Group::context(
        ops![DescribeSlotType],
        "slotTypeId, botId, botVersion, localeId",
    ),
    Group::context(
        ops![DescribeTestExecution, GetTestExecutionArtifactsUrl],
        "testExecutionId",
    ),
    Group::context(ops![DescribeTestSet, ListTestSetRecords], "testSetId"),
    Group::context(
        ops![DescribeTestSetDiscrepancyReport],
        "testSetDiscrepancyReportId",
    ),
    Group::context(ops![DescribeTestSetGeneration], "testSetGenerationId"),
    Group::context(
        ops![ListAggregatedUtterances],
        "botId, localeId, aggregationDuration",
    ),
    Group::context(ops![ListBuiltInIntents, ListBuiltInSlotTypes], "localeId"),
    Group::summary(ops![
        ListExports,
        ListImports,
        ListTestExecutions,
        ListTestSets
    ]),
    Group::context(
        ops![
            ListIntentMetrics,
            ListIntentStageMetrics,
            ListSessionMetrics,
            ListUtteranceMetrics
        ],
        "botId, startDateTime, endDateTime, metrics",
    ),
    Group::context(
        ops![ListIntentPaths],
        "botId, startDateTime, endDateTime, intentPath",
    ),
    Group::context(
        ops![ListSessionAnalyticsData, ListUtteranceAnalyticsData],
        "botId, startDateTime, endDateTime",
    ),
    Group::context(ops![ListSlots], "botId, botVersion, localeId, intentId"),
    Group::context(ops![ListTagsForResource], "resourceARN"),
    Group::context(
        ops![ListTestExecutionResultItems],
        "testExecutionId, resultFilterBy",
    ),
    Group::context(
        ops![SearchAssociatedTranscripts],
        "botId, botVersion, localeId, botRecommendationId, filters",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListBots",
        "botSummaries",
        Id::Key(&["botId"]),
        Some(("nextToken", "nextToken")),
        &["botId", "botName", "botStatus", "botType"],
        None,
    ),
    Resource {
        bindings: &[("botId", "ListBots", "botId")],
        ..Resource::regional_inventory(
            "ListBotAliases",
            "botAliasSummaries",
            Id::Correlated(&["botId"], &["botAliasId"]),
            Some(("nextToken", "nextToken")),
            &["botAliasId", "botAliasName", "botVersion", "botAliasStatus"],
            None,
        )
    },
    Resource {
        bindings: &[("botId", "ListBots", "botId")],
        ..Resource::regional_inventory(
            "ListBotVersions",
            "botVersionSummaries",
            Id::Correlated(&["botId"], &["botVersion"]),
            Some(("nextToken", "nextToken")),
            &["botVersion", "botName", "botStatus"],
            None,
        )
    },
];

define_overlay!("lex-models-v2", GROUPS, RESOURCES);
