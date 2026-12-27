use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        BatchCreateCustomVocabularyItem, BatchDeleteCustomVocabularyItem,
        BatchUpdateCustomVocabularyItem, BuildBotLocale, CreateBot, CreateBotAlias, CreateBotLocale,
        CreateBotReplica, CreateBotVersion, CreateExport, CreateIntent, CreateResourcePolicy,
        CreateResourcePolicyStatement, CreateSlot, CreateSlotType, CreateTestSetDiscrepancyReport,
        CreateUploadUrl, DeleteBot, DeleteBotAlias, DeleteBotAnalyzerRecommendation,
        DeleteBotLocale, DeleteBotReplica, DeleteBotVersion, DeleteCustomVocabulary, DeleteExport,
        DeleteImport, DeleteIntent, DeleteResourcePolicy, DeleteResourcePolicyStatement, DeleteSlot,
        DeleteSlotType, DeleteTestSet, DeleteUtterances, GenerateBotElement, StartBotAnalyzer,
        StartBotRecommendation, StartBotResourceGeneration, StartImport, StartTestExecution,
        StartTestSetGeneration, StopBotAnalyzer, StopBotRecommendation, TagResource, UntagResource,
        UpdateBot, UpdateBotAlias, UpdateBotLocale, UpdateBotRecommendation, UpdateExport,
        UpdateIntent, UpdateResourcePolicy, UpdateSlot, UpdateSlotType, UpdateTestSet,
    ],
    context("botId") => [DescribeBot, ListBotAnalyzerHistory, ListBotReplicas],
    context("botAliasId, botId") => [DescribeBotAlias],
    context("botId, botAnalyzerRequestId") => [DescribeBotAnalyzerRecommendation],
    context("botId, botVersion, localeId") => [
        DescribeBotLocale, DescribeCustomVocabularyMetadata, ListBotRecommendations,
        ListBotResourceGenerations, ListCustomVocabularyItems, ListIntents, ListSlotTypes,
    ],
    context("botId, botVersion, localeId, botRecommendationId") => [
        DescribeBotRecommendation, ListRecommendedIntents,
    ],
    context("botId, replicaRegion") => [
        DescribeBotReplica, ListBotAliasReplicas, ListBotVersionReplicas,
    ],
    context("botId, botVersion, localeId, generationId") => [DescribeBotResourceGeneration],
    context("botId, botVersion") => [DescribeBotVersion, ListBotLocales],
    context("exportId") => [DescribeExport],
    context("importId") => [DescribeImport],
    context("intentId, botId, botVersion, localeId") => [DescribeIntent],
    context("resourceArn") => [DescribeResourcePolicy],
    context("slotId, botId, botVersion, localeId, intentId") => [DescribeSlot],
    context("slotTypeId, botId, botVersion, localeId") => [DescribeSlotType],
    context("testExecutionId") => [DescribeTestExecution, GetTestExecutionArtifactsUrl],
    context("testSetId") => [DescribeTestSet, ListTestSetRecords],
    context("testSetDiscrepancyReportId") => [DescribeTestSetDiscrepancyReport],
    context("testSetGenerationId") => [DescribeTestSetGeneration],
    context("botId, localeId, aggregationDuration") => [ListAggregatedUtterances],
    context("localeId") => [ListBuiltInIntents, ListBuiltInSlotTypes],
    summary => [ListExports, ListImports, ListTestExecutions, ListTestSets],
    context("botId, startDateTime, endDateTime, metrics") => [
        ListIntentMetrics, ListIntentStageMetrics, ListSessionMetrics, ListUtteranceMetrics,
    ],
    context("botId, startDateTime, endDateTime, intentPath") => [ListIntentPaths],
    context("botId, startDateTime, endDateTime") => [
        ListSessionAnalyticsData, ListUtteranceAnalyticsData,
    ],
    context("botId, botVersion, localeId, intentId") => [ListSlots],
    context("resourceARN") => [ListTagsForResource],
    context("testExecutionId, resultFilterBy") => [ListTestExecutionResultItems],
    context("botId, botVersion, localeId, botRecommendationId, filters") => [
        SearchAssociatedTranscripts,
    ],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListBots", "botSummaries", Id::Key(&["botId"]), LowerNext,
        &["botId", "botName", "botStatus", "botType"]),
    Resource {
        bindings: &[("botId", "ListBots", "botId")],
        ..inventory!(Region "ListBotAliases", "botAliasSummaries", Id::Correlated(&["botId"], &["botAliasId"]), LowerNext,
            &["botAliasId", "botAliasName", "botVersion", "botAliasStatus"])
    },
    Resource {
        bindings: &[("botId", "ListBots", "botId")],
        ..inventory!(Region "ListBotVersions", "botVersionSummaries", Id::Correlated(&["botId"], &["botVersion"]), LowerNext,
            &["botVersion", "botName", "botStatus"])
    },
];

define_overlay!("lex-models-v2", GROUPS, RESOURCES);
