use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListAccessPointsForDirectoryBuckets",
            "Required selectors AccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AccessPointList, NextToken. Pinned purpose: Returns a list of the access points that are owned by the Amazon Web Services account and that are associated with the specified directory bucket. To list access points for general purpose buckets, see ListAccesspoints . To use this operation, you mu",
        ),
        (
            "ListCallerAccessGrants",
            "Required selectors AccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members NextToken, CallerAccessGrantsList. Pinned purpose: Use this API to list the access grants that grant the caller access to Amazon S3 data through S3 Access Grants. The caller (grantee) can be an Identity and Access Management (IAM) identity or Amazon Web Services Identity Center corporate directory id",
        ),
        (
            "ListMultiRegionAccessPoints",
            "Model hostPrefix {AccountId}. and hostLabel are supported, but the documented control-plane request must route/sign in us-west-2. Current Account/HomeRegion scope uses caller home and Region fans out; no fixed service routing contract exists for this global resource.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: AccountId, ResourceArn. Pinned purpose: This operation allows you to list all of the tags for a specified resource. Each tag is a label consisting of a key and value. Tags can help you organize, track costs for, and control access to resources. This operation is only supported for the following Amazon S3 resources: General purpose buckets",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "PutAccessGrantsInstanceResourcePolicy",
            "PutAccessPointConfigurationForObjectLambda",
            "PutAccessPointPolicy",
            "PutAccessPointPolicyForObjectLambda",
            "PutAccessPointScope",
            "PutBucketLifecycleConfiguration",
            "PutBucketPolicy",
            "PutBucketReplication",
            "PutBucketTagging",
            "PutBucketVersioning",
            "PutJobTagging",
            "PutMultiRegionAccessPointPolicy",
            "PutPublicAccessBlock",
            "PutStorageLensConfiguration",
            "PutStorageLensConfigurationTagging",
            "SubmitMultiRegionAccessPointRoutes",
            "TagResource",
            "UntagResource",
            "UpdateAccessGrantsLocation",
            "UpdateJobPriority",
            "UpdateJobStatus",
            "UpdateStorageLensGroup",
        ],
    )],
};
