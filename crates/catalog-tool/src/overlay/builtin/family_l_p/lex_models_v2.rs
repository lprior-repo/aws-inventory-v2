use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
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
    Group::defer(
        &["DescribeBot", "ListBotAnalyzerHistory", "ListBotReplicas"],
        "Expansion requires request context (botId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeBotAlias"],
        "Expansion requires request context (botAliasId, botId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeBotAnalyzerRecommendation"],
        "Expansion requires request context (botId, botAnalyzerRequestId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "DescribeBotLocale",
            "DescribeCustomVocabularyMetadata",
            "ListBotRecommendations",
            "ListBotResourceGenerations",
            "ListCustomVocabularyItems",
            "ListIntents",
            "ListSlotTypes",
        ],
        "Expansion requires request context (botId, botVersion, localeId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeBotRecommendation", "ListRecommendedIntents"],
        "Expansion requires request context (botId, botVersion, localeId, botRecommendationId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "DescribeBotReplica",
            "ListBotAliasReplicas",
            "ListBotVersionReplicas",
        ],
        "Expansion requires request context (botId, replicaRegion); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeBotResourceGeneration"],
        "Expansion requires request context (botId, botVersion, localeId, generationId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeBotVersion", "ListBotLocales"],
        "Expansion requires request context (botId, botVersion); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeExport"],
        "Expansion requires request context (exportId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeImport"],
        "Expansion requires request context (importId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeIntent"],
        "Expansion requires request context (intentId, botId, botVersion, localeId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeResourcePolicy"],
        "Expansion requires request context (resourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeSlot"],
        "Expansion requires request context (slotId, botId, botVersion, localeId, intentId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeSlotType"],
        "Expansion requires request context (slotTypeId, botId, botVersion, localeId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeTestExecution", "GetTestExecutionArtifactsUrl"],
        "Expansion requires request context (testExecutionId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeTestSet", "ListTestSetRecords"],
        "Expansion requires request context (testSetId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeTestSetDiscrepancyReport"],
        "Expansion requires request context (testSetDiscrepancyReportId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeTestSetGeneration"],
        "Expansion requires request context (testSetGenerationId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListAggregatedUtterances"],
        "Expansion requires request context (botId, localeId, aggregationDuration); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListBuiltInIntents", "ListBuiltInSlotTypes"],
        "Expansion requires request context (localeId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "ListExports",
            "ListImports",
            "ListTestExecutions",
            "ListTestSets",
        ],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &[
            "ListIntentMetrics",
            "ListIntentStageMetrics",
            "ListSessionMetrics",
            "ListUtteranceMetrics",
        ],
        "Expansion requires request context (botId, startDateTime, endDateTime, metrics); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListIntentPaths"],
        "Expansion requires request context (botId, startDateTime, endDateTime, intentPath); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListSessionAnalyticsData", "ListUtteranceAnalyticsData"],
        "Expansion requires request context (botId, startDateTime, endDateTime); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListSlots"],
        "Expansion requires request context (botId, botVersion, localeId, intentId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListTagsForResource"],
        "Expansion requires request context (resourceARN); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListTestExecutionResultItems"],
        "Expansion requires request context (testExecutionId, resultFilterBy); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["SearchAssociatedTranscripts"],
        "Expansion requires request context (botId, botVersion, localeId, botRecommendationId, filters); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource {
        operation: "ListBots",
        items: "botSummaries",
        id: Id::Key(&["botId"]),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["botId", "botName", "botStatus", "botType"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListBotAliases",
        items: "botAliasSummaries",
        id: Id::Correlated(&["botId"], &["botAliasId"]),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["botAliasId", "botAliasName", "botVersion", "botAliasStatus"],
        tags: None,
        bindings: &[("botId", "ListBots", "botId")],
        fixed: &[],
    },
    Resource {
        operation: "ListBotVersions",
        items: "botVersionSummaries",
        id: Id::Correlated(&["botId"], &["botVersion"]),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["botVersion", "botName", "botStatus"],
        tags: None,
        bindings: &[("botId", "ListBots", "botId")],
        fixed: &[],
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("lex-models-v2", GROUPS, RESOURCES)
}
