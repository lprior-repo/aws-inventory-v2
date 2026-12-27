use super::support::{inventory_rows, karn, reviewed_with_model_deferrals, tok2};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "dataexchange",
        inventory_rows! {
            "ListDataGrants" => listed("DataGrantSummaries", karn("Arn"), tok2("NextToken", "NextToken"),
                &["Arn", "Name", "AcceptanceState", "DataSetId", "SourceDataSetId", "Id"]),
            "ListDataSets" => listed("DataSets", karn("Arn"), tok2("NextToken", "NextToken"),
                &["Arn", "AssetType", "Id", "Name", "SourceId"]).string("Origin", "OWNED"),
            "ListReceivedDataGrants" => listed("DataGrantSummaries", karn("Arn"), tok2("NextToken", "NextToken"),
                &["Arn", "Name", "AcceptanceState", "DataSetId", "Id"]),
            "ListEventActions" => listed("EventActions", karn("Arn"), tok2("NextToken", "NextToken"),
                &["Arn", "Id"]),
            "ListDataSetRevisions" => bound("Revisions", karn("Arn"), tok2("NextToken", "NextToken"),
                &[("DataSetId", "ListDataSets", "Id")], &["Arn", "DataSetId", "Id"]),
            "ListRevisionAssets" => bound("Assets", karn("Arn"), tok2("NextToken", "NextToken"),
                &[("DataSetId", "ListDataSets", "Id"), ("RevisionId", "ListDataSetRevisions", "Id")], &[])
                .exclude(&["Assets.AssetDetails.ApiGatewayApiAsset.ApiKey", "Assets.AssetDetails.ApiGatewayApiAsset.ApiSpecificationDownloadUrl"]),
        }?,
        &[],
        &[("ListJobs", DenyReason::Secret)],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    AcceptDataGrant, CancelJob, CreateDataGrant, CreateDataSet, CreateEventAction, CreateJob,
    CreateRevision, DeleteAsset, DeleteDataGrant, DeleteDataSet, DeleteEventAction, DeleteRevision,
    GetAsset, GetDataGrant, GetDataSet, GetEventAction, GetJob, GetReceivedDataGrant, GetRevision,
    ListTagsForResource, RevokeRevision, SendApiAsset, SendDataSetNotification, StartJob,
    TagResource, UntagResource, UpdateAsset, UpdateDataSet, UpdateEventAction, UpdateRevision,
}
