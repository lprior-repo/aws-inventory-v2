use super::support::{inventory_rows, karn, next_token, reviewed_with_model_deferrals};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "dataexchange",
        inventory_rows! {
            "ListDataGrants" => listed("DataGrantSummaries", karn("Arn"), next_token(),
                &["Arn", "Name", "AcceptanceState", "DataSetId", "SourceDataSetId", "Id"]),
            "ListDataSets" => listed("DataSets", karn("Arn"), next_token(),
                &["Arn", "AssetType", "Id", "Name", "SourceId"]).string("Origin", "OWNED"),
            "ListReceivedDataGrants" => listed("DataGrantSummaries", karn("Arn"), next_token(),
                &["Arn", "Name", "AcceptanceState", "DataSetId", "Id"]),
            "ListEventActions" => listed("EventActions", karn("Arn"), next_token(),
                &["Arn", "Id"]),
            "ListDataSetRevisions" => bound("Revisions", karn("Arn"), next_token(),
                &[("DataSetId", "ListDataSets", "Id")], &["Arn", "DataSetId", "Id"]),
            "ListRevisionAssets" => bound("Assets", karn("Arn"), next_token(),
                &[("DataSetId", "ListDataSets", "Id"), ("RevisionId", "ListDataSetRevisions", "Id")], &[])
                .exclude(&["Assets.AssetDetails.ApiGatewayApiAsset.ApiKey", "Assets.AssetDetails.ApiGatewayApiAsset.ApiSpecificationDownloadUrl"]),
        }?,
        &[],
        &[("ListJobs", DenyReason::Secret)],
        MODEL_DEFERRALS,
    )
}

super::super::lowering::model_deferrals! { pub(super),
    AcceptDataGrant, CancelJob, CreateDataGrant, CreateDataSet, CreateEventAction, CreateJob,
    CreateRevision, DeleteAsset, DeleteDataGrant, DeleteDataSet, DeleteEventAction, DeleteRevision,
    GetAsset, GetDataGrant, GetDataSet, GetEventAction, GetJob, GetReceivedDataGrant, GetRevision,
    ListTagsForResource, RevokeRevision, SendApiAsset, SendDataSetNotification, StartJob,
    TagResource, UntagResource, UpdateAsset, UpdateDataSet, UpdateEventAction, UpdateRevision,
}
