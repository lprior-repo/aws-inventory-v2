use super::support::*;

const CLOUDHSM_CLASSIC_RETIRED: &str = "AWS CloudHSM Classic reached end of support on April 1, 2020; use CloudHSM v2 for current inventory.";

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "AddTagsToResource",
            &["ResourceArn", "TagList"],
            "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
        ),
        reviewed_missing_binding(
            "CreateHapg",
            &["Label"],
            "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
        ),
        reviewed_missing_binding(
            "CreateHsm",
            &["SubnetId", "SshKey", "IamRoleArn", "SubscriptionType"],
            "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
        ),
        reviewed_missing_binding(
            "CreateLunaClient",
            &["Certificate"],
            "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
        ),
        reviewed_missing_binding(
            "DeleteHapg",
            &["HapgArn"],
            "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
        ),
        reviewed_missing_binding(
            "DeleteHsm",
            &["HsmArn"],
            "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
        ),
        reviewed_missing_binding(
            "DeleteLunaClient",
            &["ClientArn"],
            "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
        ),
        ("DescribeHapg", deferred(CLOUDHSM_CLASSIC_RETIRED)),
        ("DescribeHsm", deferred(CLOUDHSM_CLASSIC_RETIRED)),
        ("DescribeLunaClient", denied(DenyReason::Content)),
        reviewed_missing_binding(
            "GetConfig",
            &["ClientArn", "ClientVersion", "HapgList"],
            "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
        ),
        (
            "ListAvailableZones",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is AZList; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
        ("ListHapgs", deferred(CLOUDHSM_CLASSIC_RETIRED)),
        ("ListHsms", deferred(CLOUDHSM_CLASSIC_RETIRED)),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("ListLunaClients", deferred(CLOUDHSM_CLASSIC_RETIRED)),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["ResourceArn"],
            "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
        ),
        reviewed_missing_binding(
            "ModifyHapg",
            &["HapgArn"],
            "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
        ),
        reviewed_missing_binding(
            "ModifyHsm",
            &["HsmArn"],
            "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
        ),
        reviewed_missing_binding(
            "ModifyLunaClient",
            &["ClientArn", "Certificate"],
            "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
        ),
        reviewed_missing_binding(
            "RemoveTagsFromResource",
            &["ResourceArn", "TagKeyList"],
            "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
        ),
    ])
}
