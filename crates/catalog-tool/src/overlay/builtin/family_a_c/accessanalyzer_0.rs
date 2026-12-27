use super::support::*;
use crate::overlay::{ContextSource, IdentityField};

plans! { part_0 {
    ("GetAnalyzer", arn_expanded_tagged("analyzer", "arn", None, &["arn"], ("analyzerName", "ListAnalyzers", "name"), "tags")?),
    ("GetArchiveRule", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: [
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
            .collect(),
            queryable: vec![path("ruleName")?],
            ..read(
                "archiveRule",
                Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("analyzerName")?),
                    IdentityField::Selected(path("ruleName")?),
                ]),
                Scope::Region,
                Paginator::None,
            )?
        }),
    ("ListAnalyzers", arn_tagged("analyzers", "arn", NEXT_TOKEN, &["arn", "name"], "tags")?),
    ("ListArchiveRules", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("analyzerName", "ListAnalyzers", "name")?,
            queryable: vec![path("ruleName")?],
            ..read(
                "archiveRules",
                Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("analyzerName")?),
                    IdentityField::Selected(path("ruleName")?),
                ]),
                Scope::Region,
                same_token("nextToken")?,
            )?
        }),
}}

model_deferrals! { pub(super),
    ApplyArchiveRule, CancelPolicyGeneration, CheckAccessNotGranted, CheckNoNewAccess,
    CheckNoPublicAccess, CreateAccessPreview, CreateAnalyzer, CreateArchiveRule, DeleteAnalyzer,
    DeleteArchiveRule, DeleteServiceLinkedAnalyzer, GenerateFindingRecommendation, GetAccessPreview,
    GetAnalyzedResource, GetFinding, GetFindingRecommendation, GetFindingV2, GetFindingsStatistics,
    ListAccessPreviewFindings, ListAccessPreviews, ListAnalyzedResources, ListFindings,
    ListFindingsV2, ListTagsForResource, StartPolicyGeneration, StartResourceScan, TagResource,
    UntagResource, UpdateAnalyzer, UpdateArchiveRule, UpdateFindings, ValidatePolicy,
}

reviewed_deferrals! {
    "CreateServiceLinkedAnalyzer" => Requires(&["type"], "Creates a service-linked analyzer managed by an Amazon Web Services service. This operation can only be invoked by authorized Amazon Web Services services. Direct customer invocation returns AccessDeniedException . Service-linked…"),
    "GetGeneratedPolicy" => Requires(&["jobId"], "Retrieves the policy that was generated using StartPolicyGeneration ."),
    "ListPolicyGenerations" => Output("policyGenerations", "Lists all of the policy generations requested in the last seven days."),
}
