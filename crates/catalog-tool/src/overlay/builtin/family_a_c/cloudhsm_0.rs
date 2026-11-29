use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AddTagsToResource",
            deferred_missing_binding(
                &["ResourceArn", "TagList"],
                "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
        (
            "CreateHapg",
            deferred_missing_binding(
                &["Label"],
                "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
        (
            "CreateHsm",
            deferred_missing_binding(
                &["SubnetId", "SshKey", "IamRoleArn", "SubscriptionType"],
                "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
        (
            "CreateLunaClient",
            deferred_missing_binding(
                &["Certificate"],
                "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
        (
            "DeleteHapg",
            deferred_missing_binding(
                &["HapgArn"],
                "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
        (
            "DeleteHsm",
            deferred_missing_binding(
                &["HsmArn"],
                "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
        (
            "DeleteLunaClient",
            deferred_missing_binding(
                &["ClientArn"],
                "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
        (
            "DescribeHapg",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("HapgArn")?,
                    Binding::From {
                        operation: name("ListHapgs")?,
                        path: path("$")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("HapgArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("HapgArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeHsm",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("HsmArn")?,
                    Binding::From {
                        operation: name("ListHsms")?,
                        path: path("$")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("HsmArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("HsmArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        ("DescribeLunaClient", denied(DenyReason::Content)),
        (
            "GetConfig",
            deferred_missing_binding(
                &["ClientArn", "ClientVersion", "HapgList"],
                "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
        (
            "ListAvailableZones",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is AZList; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
        (
            "ListHapgs",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "HapgList",
                    Identity::Arn(path("$")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListHsms",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "HsmList",
                    Identity::Arn(path("$")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListLunaClients",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "ClientList",
                    Identity::Arn(path("$")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceArn"],
                "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
        (
            "ModifyHapg",
            deferred_missing_binding(
                &["HapgArn"],
                "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
        (
            "ModifyHsm",
            deferred_missing_binding(
                &["HsmArn"],
                "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
        (
            "ModifyLunaClient",
            deferred_missing_binding(
                &["ClientArn", "Certificate"],
                "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
        (
            "RemoveTagsFromResource",
            deferred_missing_binding(
                &["ResourceArn", "TagKeyList"],
                "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…",
            ),
        ),
    ])
}
