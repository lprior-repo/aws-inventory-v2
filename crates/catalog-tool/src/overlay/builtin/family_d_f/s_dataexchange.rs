use super::support::{entries, karn, op, reviewed_with_model_deferrals, tok2};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "dataexchange",
        entries(&[
            op(
                "ListDataGrants",
                "DataGrantSummaries",
                karn("Arn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "Arn",
                "Name",
                "AcceptanceState",
                "DataSetId",
                "SourceDataSetId",
                "Id",
            ]),
            op(
                "ListDataSets",
                "DataSets",
                karn("Arn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["Arn", "AssetType", "Id", "Name", "SourceId"])
            .string("Origin", "OWNED"),
            op(
                "ListReceivedDataGrants",
                "DataGrantSummaries",
                karn("Arn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["Arn", "Name", "AcceptanceState", "DataSetId", "Id"]),
            op(
                "ListEventActions",
                "EventActions",
                karn("Arn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["Arn", "Id"]),
            op(
                "ListDataSetRevisions",
                "Revisions",
                karn("Arn"),
                tok2("NextToken", "NextToken"),
            )
            .bind(&[("DataSetId", "ListDataSets", "Id")])
            .query(&["Arn", "DataSetId", "Id"]),
            op(
                "ListRevisionAssets",
                "Assets",
                karn("Arn"),
                tok2("NextToken", "NextToken"),
            )
            .bind(&[
                ("DataSetId", "ListDataSets", "Id"),
                ("RevisionId", "ListDataSetRevisions", "Id"),
            ])
            .exclude(&[
                "Assets.AssetDetails.ApiGatewayApiAsset.ApiKey",
                "Assets.AssetDetails.ApiGatewayApiAsset.ApiSpecificationDownloadUrl",
            ]),
        ])?,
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
