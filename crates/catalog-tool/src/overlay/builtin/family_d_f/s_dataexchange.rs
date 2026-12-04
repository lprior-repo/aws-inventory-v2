use super::support::{
    arn_paged, bound, excluded, fixed_value, queried, reviewed_with_model_deferrals,
};
use crate::classes::DenyReason;
use crate::overlay::{FixedValue, NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "dataexchange",
        vec![
            queried(
                arn_paged("ListDataGrants", "DataGrantSummaries", "Arn", "NextToken")?,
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
                    arn_paged("ListDataSets", "DataSets", "Arn", "NextToken")?,
                    &["Arn", "AssetType", "Id", "Name", "SourceId"],
                )?,
                "Origin",
                FixedValue::String("OWNED".to_owned()),
            )?,
            queried(
                arn_paged(
                    "ListReceivedDataGrants",
                    "DataGrantSummaries",
                    "Arn",
                    "NextToken",
                )?,
                &["Arn", "Name", "AcceptanceState", "DataSetId", "Id"],
            )?,
            queried(
                arn_paged("ListEventActions", "EventActions", "Arn", "NextToken")?,
                &["Arn", "Id"],
            )?,
            queried(
                bound(
                    arn_paged("ListDataSetRevisions", "Revisions", "Arn", "NextToken")?,
                    &[("DataSetId", "ListDataSets", "Id")],
                )?,
                &["Arn", "DataSetId", "Id"],
            )?,
            excluded(
                bound(
                    arn_paged("ListRevisionAssets", "Assets", "Arn", "NextToken")?,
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
