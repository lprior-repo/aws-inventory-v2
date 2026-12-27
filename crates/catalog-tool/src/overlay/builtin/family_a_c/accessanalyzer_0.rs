use super::support::*;
use crate::overlay::{ContextSource, IdentityField};

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetAnalyzer",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("analyzerName", "ListAnalyzers", "name")?,
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..super::regional_arn("analyzer", "arn", None)?
            },
        ),
        (
            "GetArchiveRule",
            OperationOverlay {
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
            },
        ),
        (
            "ListAnalyzers",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?, path("name")?],
                ..super::regional_arn("analyzers", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListArchiveRules",
            OperationOverlay {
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
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "ApplyArchiveRule",
    "CancelPolicyGeneration",
    "CheckAccessNotGranted",
    "CheckNoNewAccess",
    "CheckNoPublicAccess",
    "CreateAccessPreview",
    "CreateAnalyzer",
    "CreateArchiveRule",
    "DeleteAnalyzer",
    "DeleteArchiveRule",
    "DeleteServiceLinkedAnalyzer",
    "GenerateFindingRecommendation",
    "GetAccessPreview",
    "GetAnalyzedResource",
    "GetFinding",
    "GetFindingRecommendation",
    "GetFindingV2",
    "GetFindingsStatistics",
    "ListAccessPreviewFindings",
    "ListAccessPreviews",
    "ListAnalyzedResources",
    "ListFindings",
    "ListFindingsV2",
    "ListTagsForResource",
    "StartPolicyGeneration",
    "StartResourceScan",
    "TagResource",
    "UntagResource",
    "UpdateAnalyzer",
    "UpdateArchiveRule",
    "UpdateFindings",
    "ValidatePolicy",
];

reviewed_deferrals! {
    "CreateServiceLinkedAnalyzer" => Requires(&["type"], "Creates a service-linked analyzer managed by an Amazon Web Services service. This operation can only be invoked by authorized Amazon Web Services services. Direct customer invocation returns AccessDeniedException . Service-linked…"),
    "GetGeneratedPolicy" => Requires(&["jobId"], "Retrieves the policy that was generated using StartPolicyGeneration ."),
    "ListPolicyGenerations" => Output("policyGenerations", "Lists all of the policy generations requested in the last seven days."),
}
