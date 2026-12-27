use super::policy;

reviewed_service! {
    "kendra-ranking", vec![regional!(ListRescoreExecutionPlans => "SummaryItems", key("Id"), policy::NEXT)?];
    defer "Execution-plan identifiers/status summaries are metadata. Rescore is billed semantic ranking and denied. Remaining detail/tag expansion needs separate review." => [DescribeRescoreExecutionPlan ListTagsForResource];
    Mutating => [
        CreateRescoreExecutionPlan DeleteRescoreExecutionPlan TagResource UntagResource
        UpdateRescoreExecutionPlan
    ];
    Paid => [Rescore];
}
