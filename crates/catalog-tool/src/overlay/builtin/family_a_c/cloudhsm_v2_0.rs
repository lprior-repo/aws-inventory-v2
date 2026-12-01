use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CopyBackupToRegion",
            deferred_missing_binding(
                &["DestinationRegion", "BackupId"],
                "Copy an CloudHSM cluster backup to a different region. Cross-account use: No. You cannot perform this operation on an CloudHSM backup in a different Amazon Web Services account.",
            ),
        ),
        (
            "CreateCluster",
            deferred_missing_binding(
                &["HsmType", "SubnetIds"],
                "Creates a new CloudHSM cluster. Cross-account use: Yes. To perform this operation with an CloudHSM backup in a different AWS account, specify the full backup ARN in the value of the SourceBackupId parameter.",
            ),
        ),
        (
            "CreateHsm",
            deferred_missing_binding(
                &["ClusterId", "AvailabilityZone"],
                "Creates a new hardware security module (HSM) in the specified CloudHSM cluster. Cross-account use: No. You cannot perform this operation on an CloudHSM cluster in a different Amazon Web Service account.",
            ),
        ),
        (
            "DeleteBackup",
            deferred_missing_binding(
                &["BackupId"],
                "Deletes a specified CloudHSM backup. A backup can be restored up to 7 days after the DeleteBackup request is made. For more information on restoring a backup, see RestoreBackup . Cross-account use: No. You cannot perform this…",
            ),
        ),
        (
            "DeleteCluster",
            deferred_missing_binding(
                &["ClusterId"],
                "Deletes the specified CloudHSM cluster. Before you can delete a cluster, you must delete all HSMs in the cluster. To see if the cluster contains any HSMs, use DescribeClusters . To delete an HSM, use DeleteHsm . Cross-account…",
            ),
        ),
        (
            "DeleteHsm",
            deferred_missing_binding(
                &["ClusterId"],
                "Deletes the specified HSM. To specify an HSM, you can use its identifier (ID), the IP address of the HSM's elastic network interface (ENI), or the ID of the HSM's ENI. You need to specify only one of these values. To find these…",
            ),
        ),
        (
            "DeleteResourcePolicy",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ResourceArn, Policy; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Deletes an CloudHSM resource policy. Deleting a resource policy will result in the resource being unshared and removed from any RAM resource shares. Deleting the resource policy attached to a backup will not impact any clusters…",
            ),
        ),
        (
            "DescribeBackups",
            OperationOverlay {
                tags: Some(path("TagList")?),
                queryable: vec![path("BackupId")?],
                ..read(
                    "Backups",
                    Identity::Key(vec![path("BackupId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeClusters",
            OperationOverlay {
                exclude_response_members: vec![path("Clusters.PreCoPassword")?],
                ..read(
                    "Clusters",
                    Identity::Key(vec![path("ClusterId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "GetResourcePolicy",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Policy; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves the resource policy document attached to a given resource. Cross-account use: No. You cannot perform this operation on an CloudHSM resource in a different Amazon Web Services account.",
            ),
        ),
        (
            "InitializeCluster",
            deferred_missing_binding(
                &["ClusterId", "SignedCert", "TrustAnchor"],
                "Claims an CloudHSM cluster by submitting the cluster certificate issued by your issuing certificate authority (CA) and the CA's root certificate. Before you can claim a cluster, you must sign the cluster's certificate signing…",
            ),
        ),
        (
            "ListTags",
            deferred_missing_binding(
                &["ResourceId"],
                "Gets a list of tags for the specified CloudHSM cluster. This is a paginated operation, which means that each response might contain only a subset of all the tags. When the response contains only a subset of tags, it includes a…",
            ),
        ),
        (
            "ModifyBackupAttributes",
            deferred_missing_binding(
                &["BackupId", "NeverExpires"],
                "Modifies attributes for CloudHSM backup. Cross-account use: No. You cannot perform this operation on an CloudHSM backup in a different Amazon Web Services account.",
            ),
        ),
        (
            "ModifyCluster",
            deferred_missing_binding(
                &["ClusterId"],
                "Modifies CloudHSM cluster. Cross-account use: No. You cannot perform this operation on an CloudHSM cluster in a different Amazon Web Services account.",
            ),
        ),
        (
            "PutResourcePolicy",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ResourceArn, Policy; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Creates or updates an CloudHSM resource policy. A resource policy helps you to define the IAM entity (for example, an Amazon Web Services account) that can manage your CloudHSM resources. The following resources support CloudHSM…",
            ),
        ),
        (
            "RestoreBackup",
            deferred_missing_binding(
                &["BackupId"],
                "Restores a specified CloudHSM backup that is in the PENDING_DELETION state. For more information on deleting a backup, see DeleteBackup . Cross-account use: No. You cannot perform this operation on an CloudHSM backup in a…",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceId", "TagList"],
                "Adds or overwrites one or more tags for the specified CloudHSM cluster. Cross-account use: No. You cannot perform this operation on an CloudHSM resource in a different Amazon Web Services account.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceId", "TagKeyList"],
                "Removes the specified tag or tags from the specified CloudHSM cluster. Cross-account use: No. You cannot perform this operation on an CloudHSM resource in a different Amazon Web Services account.",
            ),
        ),
    ])
}
