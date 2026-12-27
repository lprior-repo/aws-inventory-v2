use super::support::{corr, inventory_rows, karn, kkey, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "ecr-public",
        inventory_rows! {
            "DescribeRegistries" => listed("registries", karn("registryArn"), tok("nextToken"),
                &["registryArn", "registryId"]).account(),
            "DescribeRepositories" => listed("repositories", karn("repositoryArn"), tok("nextToken"),
                &["repositoryArn", "registryId", "repositoryName"]).account(),
            "DescribeImages" => bound("imageDetails", kkey(&["registryId", "repositoryName", "imageDigest"]),
                tok("nextToken"), &[("repositoryName", "DescribeRepositories", "repositoryName")],
                &["registryId", "repositoryName", "imageDigest"]).account(),
            "DescribeImageTags" => bound("imageTagDetails", corr(&["repositoryName"], &["imageTag"]),
                tok("nextToken"), &[("repositoryName", "DescribeRepositories", "repositoryName")],
                &["imageTag", "createdAt", "imageDetail.imageDigest"]).account(),
        }?,
        &[super::s_ecr_public_decisions_0::ENTRIES],
        &[
            ("GetAuthorizationToken", DenyReason::Secret),
            ("GetRepositoryCatalogData", DenyReason::Content),
        ],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    BatchCheckLayerAvailability, BatchDeleteImage, CompleteLayerUpload, CreateRepository,
    DeleteRepository, DeleteRepositoryPolicy, GetRepositoryPolicy, InitiateLayerUpload,
    ListTagsForResource, PutImage, PutRepositoryCatalogData, SetRepositoryPolicy, TagResource,
    UntagResource, UploadLayerPart,
}
