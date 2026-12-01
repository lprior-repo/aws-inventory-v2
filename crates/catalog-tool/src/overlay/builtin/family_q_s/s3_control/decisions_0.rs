use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "DissociateAccessGrantsIdentityCenter",
        "Required selectors AccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members . Pinned purpose: Dissociates the Amazon Web Services IAM Identity Center instance from the S3 Access Grants instance. Permissions You must have the s3:DissociateAccessGrantsIdentityCenter permission to use this operation. Additional Permissions You must have the sso:",
    )],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "AssociateAccessGrantsIdentityCenter",
                "CreateAccessGrant",
                "CreateAccessGrantsInstance",
                "CreateAccessGrantsLocation",
                "CreateAccessPoint",
                "CreateAccessPointForObjectLambda",
                "CreateBucket",
                "CreateJob",
                "CreateMultiRegionAccessPoint",
                "CreateStorageLensGroup",
                "DeleteAccessGrant",
                "DeleteAccessGrantsInstance",
                "DeleteAccessGrantsInstanceResourcePolicy",
                "DeleteAccessGrantsLocation",
                "DeleteAccessPoint",
                "DeleteAccessPointForObjectLambda",
                "DeleteAccessPointPolicy",
                "DeleteAccessPointPolicyForObjectLambda",
                "DeleteAccessPointScope",
                "DeleteBucket",
                "DeleteBucketLifecycleConfiguration",
                "DeleteBucketPolicy",
                "DeleteBucketReplication",
                "DeleteBucketTagging",
                "DeleteJobTagging",
                "DeleteMultiRegionAccessPoint",
                "DeletePublicAccessBlock",
                "DeleteStorageLensConfiguration",
                "DeleteStorageLensConfigurationTagging",
                "DeleteStorageLensGroup",
            ],
        ),
        (DenyReason::Secret, &["GetDataAccess"]),
    ],
};
