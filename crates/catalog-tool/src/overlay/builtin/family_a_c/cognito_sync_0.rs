use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "BulkPublish",
            &["IdentityPoolId"],
            "Initiates a bulk publish of all existing datasets for an Identity Pool to the configured stream. Customers are limited to one successful bulk publish per 24 hours. Bulk publish is an asynchronous request, customers can see the…",
        ),
        reviewed_missing_binding(
            "DeleteDataset",
            &["IdentityPoolId", "IdentityId", "DatasetName"],
            "Deletes the specific dataset. The dataset will be deleted permanently, and the action can't be undone. Datasets that this dataset was merged with will no longer report the merge. Any subsequent operation on this dataset will…",
        ),
        reviewed_missing_binding(
            "DescribeDataset",
            &["IdentityPoolId", "IdentityId", "DatasetName"],
            "Gets meta data about a dataset by identity and dataset name. With Amazon Cognito Sync, each identity has access only to its own data. Thus, the credentials used to make this API call need to have access to the identity data. This…",
        ),
        reviewed_missing_binding(
            "DescribeIdentityPoolUsage",
            &["IdentityPoolId"],
            "Gets usage details (for example, data storage) about a particular identity pool. This API can only be called with developer credentials. You cannot call this API with the temporary user credentials provided by Cognito Identity.…",
        ),
        reviewed_missing_binding(
            "DescribeIdentityUsage",
            &["IdentityPoolId", "IdentityId"],
            "Gets usage information for an identity, including number of datasets and data usage. This API can be called with temporary user credentials provided by Cognito Identity or with developer credentials. DescribeIdentityUsage The…",
        ),
        reviewed_missing_binding(
            "GetBulkPublishDetails",
            &["IdentityPoolId"],
            "Get the status of the last BulkPublish operation for an identity pool. This API can only be called with developer credentials. You cannot call this API with the temporary user credentials provided by Cognito Identity.",
        ),
        reviewed_missing_binding(
            "GetCognitoEvents",
            &["IdentityPoolId"],
            "Gets the events and the corresponding Lambda functions associated with an identity pool. This API can only be called with developer credentials. You cannot call this API with the temporary user credentials provided by Cognito…",
        ),
        reviewed_missing_binding(
            "GetIdentityPoolConfiguration",
            &["IdentityPoolId"],
            "Gets the configuration settings of an identity pool. This API can only be called with developer credentials. You cannot call this API with the temporary user credentials provided by Cognito Identity. GetIdentityPoolConfiguration…",
        ),
        reviewed_missing_binding(
            "ListDatasets",
            &["IdentityPoolId", "IdentityId"],
            "Lists datasets for an identity. With Amazon Cognito Sync, each identity has access only to its own data. Thus, the credentials used to make this API call need to have access to the identity data. ListDatasets can be called with…",
        ),
        (
            "ListIdentityPoolUsage",
            OperationOverlay {
                queryable: vec![path("IdentityPoolId")?],
                ..read(
                    "IdentityPoolUsages",
                    Identity::Key(vec![path("IdentityPoolId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        ("ListRecords", denied(DenyReason::Content)),
        reviewed_missing_binding(
            "RegisterDevice",
            &["IdentityPoolId", "IdentityId", "Platform", "Token"],
            "Registers a device to receive push sync notifications. This API can only be called with temporary credentials provided by Cognito Identity. You cannot call this API with developer credentials. RegisterDevice The following…",
        ),
        reviewed_missing_binding(
            "SetCognitoEvents",
            &["IdentityPoolId", "Events"],
            "Sets the AWS Lambda function for a given event type for an identity pool. This request only updates the key/value pair specified. Other key/values pairs are not updated. To remove a key value pair, pass a empty value for the…",
        ),
        reviewed_missing_binding(
            "SetIdentityPoolConfiguration",
            &["IdentityPoolId"],
            "Sets the necessary configuration for push sync. This API can only be called with developer credentials. You cannot call this API with the temporary user credentials provided by Cognito Identity. SetIdentityPoolConfiguration The…",
        ),
        reviewed_missing_binding(
            "SubscribeToDataset",
            &["IdentityPoolId", "IdentityId", "DatasetName", "DeviceId"],
            "Subscribes to receive notifications when a dataset is modified by another device. This API can only be called with temporary credentials provided by Cognito Identity. You cannot call this API with developer credentials.…",
        ),
        reviewed_missing_binding(
            "UnsubscribeFromDataset",
            &["IdentityPoolId", "IdentityId", "DatasetName", "DeviceId"],
            "Unsubscribes from receiving notifications when a dataset is modified by another device. This API can only be called with temporary credentials provided by Cognito Identity. You cannot call this API with developer credentials.…",
        ),
        reviewed_missing_binding(
            "UpdateRecords",
            &[
                "IdentityPoolId",
                "IdentityId",
                "DatasetName",
                "SyncSessionToken",
            ],
            "Posts updates to records and adds and deletes records for a dataset and user. The sync count in the record patch is your last known sync count for that record. The server will reject an UpdateRecords request with a…",
        ),
    ])
}
