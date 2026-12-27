use super::support::{corr, entries, karn, kkey, op, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "ecr-public",
        entries(&[
            op(
                "DescribeRegistries",
                "registries",
                karn("registryArn"),
                tok("nextToken"),
            )
            .account()
            .query(&["registryArn", "registryId"]),
            op(
                "DescribeRepositories",
                "repositories",
                karn("repositoryArn"),
                tok("nextToken"),
            )
            .account()
            .query(&["repositoryArn", "registryId", "repositoryName"]),
            op(
                "DescribeImages",
                "imageDetails",
                kkey(&["registryId", "repositoryName", "imageDigest"]),
                tok("nextToken"),
            )
            .bind(&[("repositoryName", "DescribeRepositories", "repositoryName")])
            .account()
            .query(&["registryId", "repositoryName", "imageDigest"]),
            op(
                "DescribeImageTags",
                "imageTagDetails",
                corr(&["repositoryName"], &["imageTag"]),
                tok("nextToken"),
            )
            .bind(&[("repositoryName", "DescribeRepositories", "repositoryName")])
            .account()
            .query(&["imageTag", "createdAt", "imageDetail.imageDigest"]),
        ])?,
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
