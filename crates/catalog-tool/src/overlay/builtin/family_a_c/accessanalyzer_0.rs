use super::support::*;
use crate::overlay::{ContextSource, IdentityField};

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateServiceLinkedAnalyzer",
            deferred_missing_binding(
                &["type"],
                "Creates a service-linked analyzer managed by an Amazon Web Services service. This operation can only be invoked by authorized Amazon Web Services services. Direct customer invocation returns AccessDeniedException . Service-linked…",
            ),
        ),
        (
            "GetAnalyzer",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("analyzerName")?,
                    Binding::From {
                        operation: name("ListAnalyzers")?,
                        path: path("name")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..read(
                    "analyzer",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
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
            "GetGeneratedPolicy",
            deferred_missing_binding(
                &["jobId"],
                "Retrieves the policy that was generated using StartPolicyGeneration .",
            ),
        ),
        (
            "ListAnalyzers",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?, path("name")?],
                ..read(
                    "analyzers",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListArchiveRules",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("analyzerName")?,
                    Binding::From {
                        operation: name("ListAnalyzers")?,
                        path: path("name")?,
                    },
                )]
                .into_iter()
                .collect(),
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
        (
            "ListPolicyGenerations",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is policyGenerations; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all of the policy generations requested in the last seven days.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![])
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
