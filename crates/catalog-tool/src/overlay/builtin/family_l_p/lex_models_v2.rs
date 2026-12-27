use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "BatchCreateCustomVocabularyItem",
            "BatchDeleteCustomVocabularyItem",
            "BatchUpdateCustomVocabularyItem",
            "BuildBotLocale",
            "CreateBot",
            "CreateBotAlias",
            "CreateBotLocale",
            "CreateBotReplica",
            "CreateBotVersion",
            "CreateExport",
            "CreateIntent",
            "CreateResourcePolicy",
            "CreateResourcePolicyStatement",
            "CreateSlot",
            "CreateSlotType",
            "CreateTestSetDiscrepancyReport",
            "CreateUploadUrl",
            "DeleteBot",
            "DeleteBotAlias",
            "DeleteBotAnalyzerRecommendation",
            "DeleteBotLocale",
            "DeleteBotReplica",
            "DeleteBotVersion",
            "DeleteCustomVocabulary",
            "DeleteExport",
            "DeleteImport",
            "DeleteIntent",
            "DeleteResourcePolicy",
            "DeleteResourcePolicyStatement",
            "DeleteSlot",
            "DeleteSlotType",
            "DeleteTestSet",
            "DeleteUtterances",
            "GenerateBotElement",
            "StartBotAnalyzer",
            "StartBotRecommendation",
            "StartBotResourceGeneration",
            "StartImport",
            "StartTestExecution",
            "StartTestSetGeneration",
            "StopBotAnalyzer",
            "StopBotRecommendation",
            "TagResource",
            "UntagResource",
            "UpdateBot",
            "UpdateBotAlias",
            "UpdateBotLocale",
            "UpdateBotRecommendation",
            "UpdateExport",
            "UpdateIntent",
            "UpdateResourcePolicy",
            "UpdateSlot",
            "UpdateSlotType",
            "UpdateTestSet",
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        &["DescribeBot", "ListBotAnalyzerHistory", "ListBotReplicas"],
        "botId",
    ),
    Group::context(&["DescribeBotAlias"], "botAliasId, botId"),
    Group::context(
        &["DescribeBotAnalyzerRecommendation"],
        "botId, botAnalyzerRequestId",
    ),
    Group::context(
        &[
            "DescribeBotLocale",
            "DescribeCustomVocabularyMetadata",
            "ListBotRecommendations",
            "ListBotResourceGenerations",
            "ListCustomVocabularyItems",
            "ListIntents",
            "ListSlotTypes",
        ],
        "botId, botVersion, localeId",
    ),
    Group::context(
        &["DescribeBotRecommendation", "ListRecommendedIntents"],
        "botId, botVersion, localeId, botRecommendationId",
    ),
    Group::context(
        &[
            "DescribeBotReplica",
            "ListBotAliasReplicas",
            "ListBotVersionReplicas",
        ],
        "botId, replicaRegion",
    ),
    Group::context(
        &["DescribeBotResourceGeneration"],
        "botId, botVersion, localeId, generationId",
    ),
    Group::context(
        &["DescribeBotVersion", "ListBotLocales"],
        "botId, botVersion",
    ),
    Group::context(&["DescribeExport"], "exportId"),
    Group::context(&["DescribeImport"], "importId"),
    Group::context(&["DescribeIntent"], "intentId, botId, botVersion, localeId"),
    Group::context(&["DescribeResourcePolicy"], "resourceArn"),
    Group::context(
        &["DescribeSlot"],
        "slotId, botId, botVersion, localeId, intentId",
    ),
    Group::context(
        &["DescribeSlotType"],
        "slotTypeId, botId, botVersion, localeId",
    ),
    Group::context(
        &["DescribeTestExecution", "GetTestExecutionArtifactsUrl"],
        "testExecutionId",
    ),
    Group::context(&["DescribeTestSet", "ListTestSetRecords"], "testSetId"),
    Group::context(
        &["DescribeTestSetDiscrepancyReport"],
        "testSetDiscrepancyReportId",
    ),
    Group::context(&["DescribeTestSetGeneration"], "testSetGenerationId"),
    Group::context(
        &["ListAggregatedUtterances"],
        "botId, localeId, aggregationDuration",
    ),
    Group::context(&["ListBuiltInIntents", "ListBuiltInSlotTypes"], "localeId"),
    Group::summary(&[
        "ListExports",
        "ListImports",
        "ListTestExecutions",
        "ListTestSets",
    ]),
    Group::context(
        &[
            "ListIntentMetrics",
            "ListIntentStageMetrics",
            "ListSessionMetrics",
            "ListUtteranceMetrics",
        ],
        "botId, startDateTime, endDateTime, metrics",
    ),
    Group::context(
        &["ListIntentPaths"],
        "botId, startDateTime, endDateTime, intentPath",
    ),
    Group::context(
        &["ListSessionAnalyticsData", "ListUtteranceAnalyticsData"],
        "botId, startDateTime, endDateTime",
    ),
    Group::context(&["ListSlots"], "botId, botVersion, localeId, intentId"),
    Group::context(&["ListTagsForResource"], "resourceARN"),
    Group::context(
        &["ListTestExecutionResultItems"],
        "testExecutionId, resultFilterBy",
    ),
    Group::context(
        &["SearchAssociatedTranscripts"],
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

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("lex-models-v2", GROUPS, RESOURCES)
}
