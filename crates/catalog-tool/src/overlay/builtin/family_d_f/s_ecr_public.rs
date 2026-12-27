use super::support::{Review, corr, inventory_rows, karn, kkey, next};

service_policy! {
    "ecr-public", inventory_rows! {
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
    }?;
    defer {
        GetRegistryCatalogData => Review::Summary("Retrieves catalog metadata for a public registry."),
        PutRegistryCatalogData => Review::Summary("Create or update the catalog data for a public registry."),
    }
    deny {
        GetAuthorizationToken => Secret,
        GetRepositoryCatalogData => Content,
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    BatchCheckLayerAvailability, BatchDeleteImage, CompleteLayerUpload, CreateRepository,
    DeleteRepository, DeleteRepositoryPolicy, GetRepositoryPolicy, InitiateLayerUpload,
    ListTagsForResource, PutImage, PutRepositoryCatalogData, SetRepositoryPolicy, TagResource,
    UntagResource, UploadLayerPart,
}
