use super::support::{
    arn_paged, bound, correlated, inventory, key_paged, queried, reviewed_with_model_deferrals,
    scoped, token,
};
use crate::classes::DenyReason;
use crate::overlay::{NameError, Scope, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "ecr-public",
        vec![
            queried(
                scoped(
                    arn_paged(
                        "DescribeRegistries",
                        "registries",
                        "registryArn",
                        "nextToken",
                    )?,
                    Scope::Account,
                ),
                &["registryArn", "registryId"],
            )?,
            queried(
                scoped(
                    arn_paged(
                        "DescribeRepositories",
                        "repositories",
                        "repositoryArn",
                        "nextToken",
                    )?,
                    Scope::Account,
                ),
                &["repositoryArn", "registryId", "repositoryName"],
            )?,
            queried(
                scoped(
                    bound(
                        key_paged(
                            "DescribeImages",
                            "imageDetails",
                            &["registryId", "repositoryName", "imageDigest"],
                            "nextToken",
                        )?,
                        &[("repositoryName", "DescribeRepositories", "repositoryName")],
                    )?,
                    Scope::Account,
                ),
                &["registryId", "repositoryName", "imageDigest"],
            )?,
            queried(
                scoped(
                    bound(
                        inventory(
                            "DescribeImageTags",
                            "imageTagDetails",
                            correlated(&["repositoryName"], &["imageTag"])?,
                            token("nextToken", "nextToken")?,
                        )?,
                        &[("repositoryName", "DescribeRepositories", "repositoryName")],
                    )?,
                    Scope::Account,
                ),
                &["imageTag", "createdAt", "imageDetail.imageDigest"],
            )?,
        ],
        &[super::s_ecr_public_decisions_0::ENTRIES],
        &[
            ("GetAuthorizationToken", DenyReason::Secret),
            ("GetRepositoryCatalogData", DenyReason::Content),
        ],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "BatchCheckLayerAvailability",
    "BatchDeleteImage",
    "CompleteLayerUpload",
    "CreateRepository",
    "DeleteRepository",
    "DeleteRepositoryPolicy",
    "GetRepositoryPolicy",
    "InitiateLayerUpload",
    "ListTagsForResource",
    "PutImage",
    "PutRepositoryCatalogData",
    "SetRepositoryPolicy",
    "TagResource",
    "UntagResource",
    "UploadLayerPart",
];
