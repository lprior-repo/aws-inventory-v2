use super::support::{Review, corr, karn, kkey, next, op};
use crate::overlay::{ExecutionBranch, FixedValue, MemberPath, NameError, Scope};

service_policy! {
    "ecr", vec![
        op(
            "DescribeRepositories",
            "repositories",
            karn("repositoryArn"),
            next(),
        )
        .query(&["repositoryArn", "registryId", "repositoryName"])
        .entry()?,
        op(
            "DescribePullThroughCacheRules",
            "pullThroughCacheRules",
            kkey(&["registryId", "ecrRepositoryPrefix"]),
            next(),
        )
        .query(&[
            "registryId",
            "ecrRepositoryPrefix",
            "credentialArn",
            "customRoleArn",
        ])
        .entry()?,
        op(
            "DescribeRepositoryCreationTemplates",
            "repositoryCreationTemplates",
            kkey(&["prefix"]),
            next(),
        )
        .query(&["prefix", "customRoleArn"])
        .entry()?,
        op(
            "ListReplicationBackfills",
            "backfills",
            kkey(&["replicationBackfillId"]),
            next(),
        )
        .query(&["replicationBackfillId", "status"])
        .entry()?,
        op(
            "DescribeReplicationBackfillResults",
            "results",
            corr(
                &["replicationBackfillId"],
                &["repositoryName", "imageId.imageDigest", "imageId.imageTag"],
            ),
            next(),
        )
        .bind(&[(
            "replicationBackfillId",
            "ListReplicationBackfills",
            "replicationBackfillId",
        )])
        .query(&[
            "repositoryName",
            "imageId.imageDigest",
            "imageId.imageTag",
            "status",
            "failureCode",
        ])
        .entry()?,
        images()?,
    ];
    defer {
        DeleteRegistryPolicy => Review::Summary("Deletes the registry permissions policy."),
        DeleteSigningConfiguration => Review::Summary("Deletes the registry's signing configuration."),
        DescribeRegistry => Review::Summary("Describes the settings for a registry."),
        GetRegistryPolicy => Review::Summary("Retrieves the permissions policy for a registry."),
        GetRegistryScanningConfiguration => Review::Summary("Retrieves the scanning configuration for a registry."),
        GetSigningConfiguration => Review::Summary("Retrieves the registry's signing configuration, which defines rules for automatically signing images using Amazon Web Services Signer."),
        ListPullTimeUpdateExclusions => Review::Summary("Lists the IAM principals that are excluded from having their image pull times recorded."),
        PutRegistryScanningConfiguration => Review::Summary("Creates or updates the scanning configuration for your private registry."),
    }
    deny {
        GetAuthorizationToken => Secret,
        BatchGetImage => Content,
        GetDownloadUrlForLayer => Content,
    }
    model: MODEL_DEFERRALS;
}

fn images() -> Result<super::support::Entry, NameError> {
    let mut entry = op(
        "DescribeImages",
        "imageDetails",
        kkey(&["registryId", "repositoryName", "imageDigest"]),
        next(),
    )
    .bind(&[("repositoryName", "DescribeRepositories", "repositoryName")])
    .query(&["registryId", "repositoryName", "imageDigest", "imageStatus"])
    .entry()?;
    entry.1.branches = ["ACTIVE", "ARCHIVED", "ACTIVATING"]
        .into_iter()
        .map(|status| {
            Ok(ExecutionBranch {
                discriminator: status.to_owned(),
                fixed: [(
                    MemberPath::new("filter.imageStatus")?,
                    FixedValue::String(status.to_owned()),
                )]
                .into_iter()
                .collect(),
                bind: Default::default(),
                emission: None,
                row_policy: None,
                scope: Scope::Region,
                request_region: None,
            })
        })
        .collect::<Result<_, NameError>>()?;
    Ok(entry)
}

super::super::lowering::model_deferrals! { pub(super),
    BatchCheckLayerAvailability, BatchDeleteImage, BatchGetRepositoryScanningConfiguration,
    CompleteLayerUpload, CreatePullThroughCacheRule, CreateRepository,
    CreateRepositoryCreationTemplate, DeleteLifecyclePolicy, DeletePullThroughCacheRule,
    DeleteRepository, DeleteRepositoryCreationTemplate, DeleteRepositoryPolicy,
    DeregisterPullTimeUpdateExclusion, DescribeImageReplicationStatus, DescribeImageScanFindings,
    DescribeImageSigningStatus, GetAccountSetting, GetLifecyclePolicy, GetLifecyclePolicyPreview,
    GetRepositoryPolicy, InitiateLayerUpload, ListImageReferrers, ListImages, ListTagsForResource,
    PutAccountSetting, PutImage, PutImageScanningConfiguration, PutImageTagMutability,
    PutLifecyclePolicy, PutRegistryPolicy, PutReplicationConfiguration, PutSigningConfiguration,
    RegisterPullTimeUpdateExclusion, SetRepositoryPolicy, StartImageScan, StartLifecyclePolicyPreview,
    StartReplicationBackfill, StopReplicationBackfill, TagResource, UntagResource,
    UpdateImageStorageClass, UpdatePullThroughCacheRule, UpdateRepositoryCreationTemplate,
    UploadLayerPart, ValidatePullThroughCacheRule,
}
