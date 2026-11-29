use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociateRepository",
            deferred_missing_binding(
                &["Repository"],
                "Use to associate an Amazon Web Services CodeCommit repository or a repository managed by Amazon Web Services CodeStar Connections with Amazon CodeGuru Reviewer. When you associate a repository, CodeGuru Reviewer reviews source…",
            ),
        ),
        (
            "CreateCodeReview",
            deferred_missing_binding(
                &["Name", "RepositoryAssociationArn", "Type"],
                "Use to create a code review with a CodeReviewType of RepositoryAnalysis . This type of code review analyzes all code under a specified branch in an associated repository. PullRequest code reviews are automatically triggered by a…",
            ),
        ),
        (
            "DescribeCodeReview",
            deferred_missing_binding(
                &["CodeReviewArn"],
                "Returns the metadata associated with the code review along with its status.",
            ),
        ),
        (
            "DescribeRecommendationFeedback",
            deferred_missing_binding(
                &["CodeReviewArn", "RecommendationId"],
                "Describes the customer feedback for a CodeGuru Reviewer recommendation.",
            ),
        ),
        (
            "DescribeRepositoryAssociation",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("AssociationArn")?,
                    Binding::From {
                        operation: name("ListRepositoryAssociations")?,
                        path: path("AssociationArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("AssociationArn")?],
                ..read(
                    "RepositoryAssociation",
                    Identity::Arn(path("AssociationArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DisassociateRepository",
            deferred_missing_binding(
                &["AssociationArn"],
                "Removes the association between Amazon CodeGuru Reviewer and a repository.",
            ),
        ),
        (
            "ListCodeReviews",
            deferred_missing_binding(
                &["Type"],
                "Lists all the code reviews that the customer has created in the past 90 days.",
            ),
        ),
        (
            "ListRecommendationFeedback",
            deferred_missing_binding(
                &["CodeReviewArn"],
                "Returns a list of RecommendationFeedbackSummary objects that contain customer recommendation feedback for all CodeGuru Reviewer users.",
            ),
        ),
        (
            "ListRecommendations",
            deferred_missing_binding(
                &["CodeReviewArn"],
                "Returns the list of all recommendations for a completed code review.",
            ),
        ),
        (
            "ListRepositoryAssociations",
            OperationOverlay {
                queryable: vec![path("AssociationArn")?],
                ..read(
                    "RepositoryAssociationSummaries",
                    Identity::Arn(path("AssociationArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Returns the list of tags associated with an associated repository resource.",
            ),
        ),
        (
            "PutRecommendationFeedback",
            deferred_missing_binding(
                &["CodeReviewArn", "RecommendationId", "Reactions"],
                "Stores customer feedback for a CodeGuru Reviewer recommendation. When this API is called again with different reactions the previous feedback is overwritten.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "Tags"],
                "Adds one or more tags to an associated repository.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "TagKeys"],
                "Removes a tag from an associated repository.",
            ),
        ),
    ])
}
