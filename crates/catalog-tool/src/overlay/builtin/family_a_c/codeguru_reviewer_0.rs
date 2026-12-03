use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "AssociateRepository",
            &["Repository"],
            "Use to associate an Amazon Web Services CodeCommit repository or a repository managed by Amazon Web Services CodeStar Connections with Amazon CodeGuru Reviewer. When you associate a repository, CodeGuru Reviewer reviews source…",
        ),
        reviewed_missing_binding(
            "CreateCodeReview",
            &["Name", "RepositoryAssociationArn", "Type"],
            "Use to create a code review with a CodeReviewType of RepositoryAnalysis . This type of code review analyzes all code under a specified branch in an associated repository. PullRequest code reviews are automatically triggered by a…",
        ),
        reviewed_missing_binding(
            "DescribeCodeReview",
            &["CodeReviewArn"],
            "Returns the metadata associated with the code review along with its status.",
        ),
        reviewed_missing_binding(
            "DescribeRecommendationFeedback",
            &["CodeReviewArn", "RecommendationId"],
            "Describes the customer feedback for a CodeGuru Reviewer recommendation.",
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
                ..super::regional_arn("RepositoryAssociation", "AssociationArn", None)?
            },
        ),
        reviewed_missing_binding(
            "DisassociateRepository",
            &["AssociationArn"],
            "Removes the association between Amazon CodeGuru Reviewer and a repository.",
        ),
        reviewed_missing_binding(
            "ListCodeReviews",
            &["Type"],
            "Lists all the code reviews that the customer has created in the past 90 days.",
        ),
        reviewed_missing_binding(
            "ListRecommendationFeedback",
            &["CodeReviewArn"],
            "Returns a list of RecommendationFeedbackSummary objects that contain customer recommendation feedback for all CodeGuru Reviewer users.",
        ),
        reviewed_missing_binding(
            "ListRecommendations",
            &["CodeReviewArn"],
            "Returns the list of all recommendations for a completed code review.",
        ),
        (
            "ListRepositoryAssociations",
            OperationOverlay {
                queryable: vec![path("AssociationArn")?],
                ..super::regional_arn(
                    "RepositoryAssociationSummaries",
                    "AssociationArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["resourceArn"],
            "Returns the list of tags associated with an associated repository resource.",
        ),
        reviewed_missing_binding(
            "PutRecommendationFeedback",
            &["CodeReviewArn", "RecommendationId", "Reactions"],
            "Stores customer feedback for a CodeGuru Reviewer recommendation. When this API is called again with different reactions the previous feedback is overwritten.",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["resourceArn", "Tags"],
            "Adds one or more tags to an associated repository.",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["resourceArn", "TagKeys"],
            "Removes a tag from an associated repository.",
        ),
    ])
}
