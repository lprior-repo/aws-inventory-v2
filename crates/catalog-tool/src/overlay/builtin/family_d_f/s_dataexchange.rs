use super::support::{
    arn, bound, excluded, fixed_value, inventory, queried, reviewed_with_model_deferrals, token,
};
use crate::classes::DenyReason;
use crate::overlay::{FixedValue, NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "dataexchange",
        vec![
            queried(
                inventory(
                    "ListDataGrants",
                    "DataGrantSummaries",
                    arn("Arn")?,
                    token("NextToken", "NextToken")?,
                )?,
                &[
                    "Arn",
                    "Name",
                    "AcceptanceState",
                    "DataSetId",
                    "SourceDataSetId",
                    "Id",
                ],
            )?,
            fixed_value(
                queried(
                    inventory(
                        "ListDataSets",
                        "DataSets",
                        arn("Arn")?,
                        token("NextToken", "NextToken")?,
                    )?,
                    &["Arn", "AssetType", "Id", "Name", "SourceId"],
                )?,
                "Origin",
                FixedValue::String("OWNED".to_owned()),
            )?,
            queried(
                inventory(
                    "ListReceivedDataGrants",
                    "DataGrantSummaries",
                    arn("Arn")?,
                    token("NextToken", "NextToken")?,
                )?,
                &["Arn", "Name", "AcceptanceState", "DataSetId", "Id"],
            )?,
            queried(
                inventory(
                    "ListEventActions",
                    "EventActions",
                    arn("Arn")?,
                    token("NextToken", "NextToken")?,
                )?,
                &["Arn", "Id"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListDataSetRevisions",
                        "Revisions",
                        arn("Arn")?,
                        token("NextToken", "NextToken")?,
                    )?,
                    &[("DataSetId", "ListDataSets", "Id")],
                )?,
                &["Arn", "DataSetId", "Id"],
            )?,
            excluded(
                bound(
                    inventory(
                        "ListRevisionAssets",
                        "Assets",
                        arn("Arn")?,
                        token("NextToken", "NextToken")?,
                    )?,
                    &[
                        ("DataSetId", "ListDataSets", "Id"),
                        ("RevisionId", "ListDataSetRevisions", "Id"),
                    ],
                )?,
                &[
                    "Assets.AssetDetails.ApiGatewayApiAsset.ApiKey",
                    "Assets.AssetDetails.ApiGatewayApiAsset.ApiSpecificationDownloadUrl",
                ],
            )?,
        ],
        &[],
        &[("ListJobs", DenyReason::Secret)],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AcceptDataGrant",
    "CancelJob",
    "CreateDataGrant",
    "CreateDataSet",
    "CreateEventAction",
    "CreateJob",
    "CreateRevision",
    "DeleteAsset",
    "DeleteDataGrant",
    "DeleteDataSet",
    "DeleteEventAction",
    "DeleteRevision",
    "GetAsset",
    "GetDataGrant",
    "GetDataSet",
    "GetEventAction",
    "GetJob",
    "GetReceivedDataGrant",
    "GetRevision",
    "ListTagsForResource",
    "RevokeRevision",
    "SendApiAsset",
    "SendDataSetNotification",
    "StartJob",
    "TagResource",
    "UntagResource",
    "UpdateAsset",
    "UpdateDataSet",
    "UpdateEventAction",
    "UpdateRevision",
];
