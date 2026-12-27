use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeRepositoryAssociation",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding(
                    "AssociationArn",
                    "ListRepositoryAssociations",
                    "AssociationArn",
                )?,
                queryable: vec![path("AssociationArn")?],
                ..super::regional_arn("RepositoryAssociation", "AssociationArn", None)?
            },
        ),
        arn_listing(
            "ListRepositoryAssociations",
            "RepositoryAssociationSummaries",
            "AssociationArn",
            "NextToken",
        )?,
    ])
}

reviewed_deferrals! {
    "AssociateRepository" => Requires(&["Repository"], "Use to associate an Amazon Web Services CodeCommit repository or a repository managed by Amazon Web Services CodeStar Connections with Amazon CodeGuru Reviewer. When you associate a repository, CodeGuru Reviewer reviews source…"),
    "CreateCodeReview" => Requires(&["Name", "RepositoryAssociationArn", "Type"], "Use to create a code review with a CodeReviewType of RepositoryAnalysis . This type of code review analyzes all code under a specified branch in an associated repository. PullRequest code reviews are automatically triggered by a…"),
    "DescribeCodeReview" => Requires(&["CodeReviewArn"], "Returns the metadata associated with the code review along with its status."),
    "DescribeRecommendationFeedback" => Requires(&["CodeReviewArn", "RecommendationId"], "Describes the customer feedback for a CodeGuru Reviewer recommendation."),
    "DisassociateRepository" => Requires(&["AssociationArn"], "Removes the association between Amazon CodeGuru Reviewer and a repository."),
    "ListCodeReviews" => Requires(&["Type"], "Lists all the code reviews that the customer has created in the past 90 days."),
    "ListRecommendationFeedback" => Requires(&["CodeReviewArn"], "Returns a list of RecommendationFeedbackSummary objects that contain customer recommendation feedback for all CodeGuru Reviewer users."),
    "ListRecommendations" => Requires(&["CodeReviewArn"], "Returns the list of all recommendations for a completed code review."),
    "ListTagsForResource" => Requires(&["resourceArn"], "Returns the list of tags associated with an associated repository resource."),
    "PutRecommendationFeedback" => Requires(&["CodeReviewArn", "RecommendationId", "Reactions"], "Stores customer feedback for a CodeGuru Reviewer recommendation. When this API is called again with different reactions the previous feedback is overwritten."),
    "TagResource" => Requires(&["resourceArn", "Tags"], "Adds one or more tags to an associated repository."),
    "UntagResource" => Requires(&["resourceArn", "TagKeys"], "Removes a tag from an associated repository."),
}
