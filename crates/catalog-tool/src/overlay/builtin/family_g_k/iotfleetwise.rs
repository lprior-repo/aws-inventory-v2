use super::policy;
use crate::overlay::NameError;

reviewed_service! {
    "iotfleetwise", vec![
        ("ListFleets", metadata("fleetSummaries")?),
        regional!(ListSignalCatalogs => "summaries", arn("arn"), policy::NEXT_LOWER)?,
        ("ListModelManifests", metadata("summaries")?),
        ("ListDecoderManifests", metadata("summaries")?),
        ("ListVehicles", metadata("vehicleSummaries")?),
        ("ListCampaigns", metadata("campaignSummaries")?),
        ("ListStateTemplates", metadata("summaries")?),
    ];
    defer "Approved lists expose fleet, manifest, vehicle, campaign, signal-catalog and state-template metadata. Feature/region gates can still reject calls; signal values and detailed decoder/model content are not approved." => [
        GetCampaign GetDecoderManifest GetEncryptionConfiguration GetFleet GetLoggingOptions
        GetModelManifest GetRegisterAccountStatus GetSignalCatalog GetStateTemplate GetVehicle
        GetVehicleStatus ListDecoderManifestNetworkInterfaces ListDecoderManifestSignals
        ListFleetsForVehicle ListModelManifestNodes ListSignalCatalogNodes ListTagsForResource
        ListVehiclesInFleet
    ];
    Mutating => [
        AssociateVehicleFleet BatchCreateVehicle BatchUpdateVehicle CreateCampaign CreateDecoderManifest
        CreateFleet CreateModelManifest CreateSignalCatalog CreateStateTemplate CreateVehicle
        DeleteCampaign DeleteDecoderManifest DeleteFleet DeleteModelManifest DeleteSignalCatalog
        DeleteStateTemplate DeleteVehicle DisassociateVehicleFleet ImportDecoderManifest
        ImportSignalCatalog PutEncryptionConfiguration PutLoggingOptions RegisterAccount TagResource
        UntagResource UpdateCampaign UpdateDecoderManifest UpdateFleet UpdateModelManifest
        UpdateSignalCatalog UpdateStateTemplate UpdateVehicle
    ];
}

fn metadata(items: &str) -> Result<crate::overlay::OperationOverlay, NameError> {
    policy::fixed(
        policy::enumerate(items, policy::arn("arn")?, policy::NEXT_LOWER)?,
        "listResponseScope",
        "METADATA_ONLY",
    )
}
