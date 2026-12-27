use super::support::{corr, karn, kkey, op, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{ExecutionBranch, FixedValue, MemberPath, NameError, Scope, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "ecr",
        vec![
            op(
                "DescribeRepositories",
                "repositories",
                karn("repositoryArn"),
                tok("nextToken"),
            )
            .query(&["repositoryArn", "registryId", "repositoryName"])
            .entry()?,
            op(
                "DescribePullThroughCacheRules",
                "pullThroughCacheRules",
                kkey(&["registryId", "ecrRepositoryPrefix"]),
                tok("nextToken"),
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
                tok("nextToken"),
            )
            .query(&["prefix", "customRoleArn"])
            .entry()?,
            op(
                "ListReplicationBackfills",
                "backfills",
                kkey(&["replicationBackfillId"]),
                tok("nextToken"),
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
                tok("nextToken"),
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
        ],
        &[
            super::s_ecr_decisions_0::ENTRIES,
            super::s_ecr_decisions_1::ENTRIES,
        ],
        &[
            ("GetAuthorizationToken", DenyReason::Secret),
            ("BatchGetImage", DenyReason::Content),
            ("GetDownloadUrlForLayer", DenyReason::Content),
        ],
        MODEL_DEFERRALS,
    )
}

fn images() -> Result<super::support::Entry, NameError> {
    let mut entry = op(
        "DescribeImages",
        "imageDetails",
        kkey(&["registryId", "repositoryName", "imageDigest"]),
        tok("nextToken"),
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

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "BatchCheckLayerAvailability",
    "BatchDeleteImage",
    "BatchGetRepositoryScanningConfiguration",
    "CompleteLayerUpload",
    "CreatePullThroughCacheRule",
    "CreateRepository",
    "CreateRepositoryCreationTemplate",
    "DeleteLifecyclePolicy",
    "DeletePullThroughCacheRule",
    "DeleteRepository",
    "DeleteRepositoryCreationTemplate",
    "DeleteRepositoryPolicy",
    "DeregisterPullTimeUpdateExclusion",
    "DescribeImageReplicationStatus",
    "DescribeImageScanFindings",
    "DescribeImageSigningStatus",
    "GetAccountSetting",
    "GetLifecyclePolicy",
    "GetLifecyclePolicyPreview",
    "GetRepositoryPolicy",
    "InitiateLayerUpload",
    "ListImageReferrers",
    "ListImages",
    "ListTagsForResource",
    "PutAccountSetting",
    "PutImage",
    "PutImageScanningConfiguration",
    "PutImageTagMutability",
    "PutLifecyclePolicy",
    "PutRegistryPolicy",
    "PutReplicationConfiguration",
    "PutSigningConfiguration",
    "RegisterPullTimeUpdateExclusion",
    "SetRepositoryPolicy",
    "StartImageScan",
    "StartLifecyclePolicyPreview",
    "StartReplicationBackfill",
    "StopReplicationBackfill",
    "TagResource",
    "UntagResource",
    "UpdateImageStorageClass",
    "UpdatePullThroughCacheRule",
    "UpdateRepositoryCreationTemplate",
    "UploadLayerPart",
    "ValidatePullThroughCacheRule",
];
