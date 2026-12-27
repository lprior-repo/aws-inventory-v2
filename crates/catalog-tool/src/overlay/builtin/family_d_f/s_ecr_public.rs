use super::support::{corr, inventory_rows, karn, kkey, next, reviewed_with_model_deferrals};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "ecr-public",
        inventory_rows! {
            "DescribeRegistries" => listed("registries", karn("registryArn"), next(),
                &["registryArn", "registryId"]).account(),
            "DescribeRepositories" => listed("repositories", karn("repositoryArn"), next(),
                &["repositoryArn", "registryId", "repositoryName"]).account(),
            "DescribeImages" => bound("imageDetails", kkey(&["registryId", "repositoryName", "imageDigest"]),
                next(), &[("repositoryName", "DescribeRepositories", "repositoryName")],
                &["registryId", "repositoryName", "imageDigest"]).account(),
            "DescribeImageTags" => bound("imageTagDetails", corr(&["repositoryName"], &["imageTag"]),
                next(), &[("repositoryName", "DescribeRepositories", "repositoryName")],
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

super::super::lowering::model_deferrals! { pub(super),
    BatchCheckLayerAvailability, BatchDeleteImage, CompleteLayerUpload, CreateRepository,
    DeleteRepository, DeleteRepositoryPolicy, GetRepositoryPolicy, InitiateLayerUpload,
    ListTagsForResource, PutImage, PutRepositoryCatalogData, SetRepositoryPolicy, TagResource,
    UntagResource, UploadLayerPart,
}
