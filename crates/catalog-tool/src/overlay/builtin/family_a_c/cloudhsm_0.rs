service_policy! { "cloudhsm";
    calls plans [
        ("DescribeHapg", deferred(CLOUDHSM_CLASSIC_RETIRED)),
        ("DescribeHsm", deferred(CLOUDHSM_CLASSIC_RETIRED)),
        ("DescribeLunaClient", denied(DenyReason::Content)),
        ("ListHapgs", deferred(CLOUDHSM_CLASSIC_RETIRED)),
        ("ListHsms", deferred(CLOUDHSM_CLASSIC_RETIRED)),
        ("ListLunaClients", deferred(CLOUDHSM_CLASSIC_RETIRED)),
    ]
    review {
        "AddTagsToResource" => Requires(&["ResourceArn", "TagList"], "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…"),
        "CreateHapg" => Requires(&["Label"], "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…"),
        "CreateHsm" => Requires(&["SubnetId", "SshKey", "IamRoleArn", "SubscriptionType"], "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…"),
        "CreateLunaClient" => Requires(&["Certificate"], "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…"),
        "DeleteHapg" => Requires(&["HapgArn"], "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…"),
        "DeleteHsm" => Requires(&["HsmArn"], "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…"),
        "DeleteLunaClient" => Requires(&["ClientArn"], "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…"),
        "GetConfig" => Requires(&["ClientArn", "ClientVersion", "HapgList"], "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…"),
        "ListAvailableZones" => Output("AZList", "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…"),
        "ListTagsForResource" => Requires(&["ResourceArn"], "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…"),
        "ModifyHapg" => Requires(&["HapgArn"], "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…"),
        "ModifyHsm" => Requires(&["HsmArn"], "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…"),
        "ModifyLunaClient" => Requires(&["ClientArn", "Certificate"], "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…"),
        "RemoveTagsFromResource" => Requires(&["ResourceArn", "TagKeyList"], "This is documentation for AWS CloudHSM Classic . For more information, see AWS CloudHSM Classic FAQs , the AWS CloudHSM Classic User Guide , and the AWS CloudHSM Classic API Reference . For information about the current version…"),
    }
}

const CLOUDHSM_CLASSIC_RETIRED: &str = "AWS CloudHSM Classic reached end of support on April 1, 2020; use CloudHSM v2 for current inventory.";
