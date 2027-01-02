use crate::overlay::ContextSource;

service_policy! { "accessanalyzer";
    calls plans [
        ("GetAnalyzer", arn_expanded_tagged("analyzer", "arn", &None, &["arn"], &expanded_tagged(&("analyzerName", "ListAnalyzers", "name"), "tags"))?),
        ("GetArchiveRule", project!(
                read("archiveRule", correlated(&["analyzerName"], &["ruleName"])?, Scope::Region, Paginator::None)?, ["ruleName"],
                expand: [
                    (
                        path("analyzerName")?,
                        Binding::Context {
                            operation: name("ListArchiveRules")?,
                            source: ContextSource::Request,
                            path: path("analyzerName")?,
                        },
                    ),
                    (
                        path("ruleName")?,
                        Binding::From {
                            operation: name("ListArchiveRules")?,
                            path: path("ruleName")?,
                        },
                    ),
                ]
                .into_iter()
                .collect())),
        ("ListAnalyzers", arn_tagged("analyzers", "arn", &NEXT_TOKEN, &["arn", "name"], "tags")?),
        ("ListArchiveRules", project!(
                read("archiveRules", correlated(&["analyzerName"], &["ruleName"])?, Scope::Region, same_token("nextToken")?)?, ["ruleName"],
                expand: from_binding("analyzerName", "ListAnalyzers", "name")?)),
    ]
    review {
        "CreateServiceLinkedAnalyzer" => Requires(&["type"], "Creates a service-linked analyzer managed by an Amazon Web Services service. This operation can only be invoked by authorized Amazon Web Services services. Direct customer invocation returns AccessDeniedException . Service-linked…"),
        "GetGeneratedPolicy" => Requires(&["jobId"], "Retrieves the policy that was generated using StartPolicyGeneration ."),
        "ListPolicyGenerations" => Output("policyGenerations", "Lists all of the policy generations requested in the last seven days."),
    }
    model [
        ApplyArchiveRule, CancelPolicyGeneration, CheckAccessNotGranted, CheckNoNewAccess,
        CheckNoPublicAccess, CreateAccessPreview, CreateAnalyzer, CreateArchiveRule, DeleteAnalyzer,
        DeleteArchiveRule, DeleteServiceLinkedAnalyzer, GenerateFindingRecommendation, GetAccessPreview,
        GetAnalyzedResource, GetFinding, GetFindingRecommendation, GetFindingV2, GetFindingsStatistics,
        ListAccessPreviewFindings, ListAccessPreviews, ListAnalyzedResources, ListFindings,
        ListFindingsV2, ListTagsForResource, StartPolicyGeneration, StartResourceScan, TagResource,
        UntagResource, UpdateAnalyzer, UpdateArchiveRule, UpdateFindings, ValidatePolicy,
    ]
}
