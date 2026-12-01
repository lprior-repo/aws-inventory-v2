use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        (
            "ListVaults",
            policy::query(
                policy::fixed(
                    policy::enumerate(
                        "VaultList",
                        policy::arn("VaultARN")?,
                        Some(("marker", "Marker")),
                    )?,
                    "accountId",
                    "-",
                )?,
                &["VaultARN"],
            )?,
        ),
        (
            "ListProvisionedCapacity",
            policy::query(
                policy::fixed(
                    policy::enumerate("ProvisionedCapacityList", policy::key("CapacityId")?, None)?,
                    "accountId",
                    "-",
                )?,
                &["CapacityId", "StartDate", "ExpirationDate"],
            )?,
        ),
    ];
    policy::finish(
        "glacier",
        approved,
        DEFERRED,
        "ListJobs and ListMultipartUploads require accountId='-' and vaultName from callable ListVaults, but Glacier job and in-progress upload records are transient retrieval/content workflows rather than durable inventory resources. ListParts additionally requires uploadId from the deferred ListMultipartUploads operation and exposes part-level upload state. Vaults and provisioned-capacity units remain approved; purchases, archive retrieval and mutations remain denied.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Content, CONTENT),
        ],
    )
}

const DEFERRED: &[&str] = &[
    "DescribeJob",
    "DescribeVault",
    "GetDataRetrievalPolicy",
    "GetVaultAccessPolicy",
    "GetVaultLock",
    "GetVaultNotifications",
    "ListJobs",
    "ListMultipartUploads",
    "ListParts",
    "ListTagsForVault",
];

const MUTATING: &[&str] = &[
    "AbortMultipartUpload",
    "AbortVaultLock",
    "AddTagsToVault",
    "CompleteMultipartUpload",
    "CompleteVaultLock",
    "CreateVault",
    "DeleteArchive",
    "DeleteVault",
    "DeleteVaultAccessPolicy",
    "DeleteVaultNotifications",
    "InitiateJob",
    "InitiateMultipartUpload",
    "InitiateVaultLock",
    "PurchaseProvisionedCapacity",
    "RemoveTagsFromVault",
    "SetDataRetrievalPolicy",
    "SetVaultAccessPolicy",
    "SetVaultNotifications",
    "UploadArchive",
    "UploadMultipartPart",
];

const CONTENT: &[&str] = &["GetJobOutput"];
