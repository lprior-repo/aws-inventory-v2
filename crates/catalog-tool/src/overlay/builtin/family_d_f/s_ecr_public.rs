use super::support::{
    arn, bound, inventory, key, queried, reviewed_with_model_deferrals, scoped, token,
};
use crate::classes::DenyReason;
use crate::overlay::{NameError, Scope, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "ecr-public",
        vec![
            queried(
                scoped(
                    inventory(
                        "DescribeRegistries",
                        "registries",
                        arn("registryArn")?,
                        token("nextToken", "nextToken")?,
                    )?,
                    Scope::Account,
                ),
                &["registryArn", "registryId"],
            )?,
            queried(
                scoped(
                    inventory(
                        "DescribeRepositories",
                        "repositories",
                        arn("repositoryArn")?,
                        token("nextToken", "nextToken")?,
                    )?,
                    Scope::Account,
                ),
                &["repositoryArn", "registryId", "repositoryName"],
            )?,
            queried(
                scoped(
                    bound(
                        inventory(
                            "DescribeImages",
                            "imageDetails",
                            key(&["registryId", "repositoryName", "imageDigest"])?,
                            token("nextToken", "nextToken")?,
                        )?,
                        &[("repositoryName", "DescribeRepositories", "repositoryName")],
                    )?,
                    Scope::Account,
                ),
                &["registryId", "repositoryName", "imageDigest"],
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
    "DescribeImageTags",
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
