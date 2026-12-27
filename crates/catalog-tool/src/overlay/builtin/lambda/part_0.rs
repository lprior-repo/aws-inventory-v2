use super::super::lowering::{arn, cursor, from_binding, operations, plan};
use super::super::path;
use crate::overlay::{ItemSelector, NameError, OperationOverlay, Paginator, ResourceEmission};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "ListCapacityProviders" => plan!(
            Enumerate Region "CapacityProviders", arn("CapacityProviderArn")?, cursor("Marker", "NextMarker")?,
            page_size: Some(50)),
        "GetCapacityProvider" => plan!(
            Expand Region "CapacityProvider", arn("CapacityProviderArn")?, Paginator::None,
            bind: from_binding("CapacityProviderName", "ListCapacityProviders", "CapacityProviderArn")?),
        "ListFunctionVersionsByCapacityProvider" => plan!(
            Expand Region "FunctionVersions", arn("FunctionArn")?, cursor("Marker", "NextMarker")?,
            page_size: Some(50),
            bind: from_binding("CapacityProviderName", "ListCapacityProviders", "CapacityProviderArn")?),
        "ListCodeSigningConfigs" => plan!(
            Enumerate Region "CodeSigningConfigs", arn("CodeSigningConfigArn")?, cursor("Marker", "NextMarker")?,
            page_size: Some(50)),
        "GetCodeSigningConfig" => plan!(
            Expand Region "CodeSigningConfig", arn("CodeSigningConfigArn")?, Paginator::None,
            bind: from_binding("CodeSigningConfigArn", "ListCodeSigningConfigs", "CodeSigningConfigArn")?),
        "ListEventSourceMappings" => plan!(
            Enumerate Region "EventSourceMappings", arn("EventSourceMappingArn")?, cursor("Marker", "NextMarker")?,
            page_size: Some(50)),
        "GetEventSourceMapping" => plan!(Expand Region "$", arn("EventSourceMappingArn")?, Paginator::None,
            bind: from_binding("UUID", "ListEventSourceMappings", "UUID")?),
        "ListLayers" => plan!(Enumerate Region "Layers", arn("LayerArn")?, cursor("Marker", "NextMarker")?,
            page_size: Some(50)),
        "ListLayerVersions" => plan!(
            Expand Region "LayerVersions", arn("LayerVersionArn")?, cursor("Marker", "NextMarker")?,
            page_size: Some(50),
            bind: from_binding("LayerName", "ListLayers", "LayerArn")?),
        "GetFunctionConfiguration" => plan!(Expand Region "$", arn("FunctionArn")?, Paginator::None,
            exclude_response_members: vec![path("Environment")?, path("ImageConfigResponse")?],
            bind: from_binding("FunctionName", "ListFunctions", "FunctionName")?),
        "ListFunctions" => plan!(
            Enumerate Region "Functions", arn("FunctionArn")?, cursor("Marker", "NextMarker")?,
            additional_resources: vec![ResourceEmission::new("function_versions", ItemSelector::parse("Functions")?, arn("FunctionArn")?)],
            exclude_response_members: vec![path("Functions.Environment")?, path("Functions.ImageConfigResponse")?],
            page_size: Some(50)),
        "ListVersionsByFunction" => plan!(
            Enumerate Region "Versions", arn("FunctionArn")?, cursor("Marker", "NextMarker")?,
            exclude_response_members: vec![
                path("Versions.Environment.Variables")?,
                path("Versions.Environment.Error")?,
                path("Versions.ImageConfigResponse.Error")?,
                path("Versions.RuntimeVersionConfig.Error")?,
            ],
            bind: from_binding("FunctionName", "ListFunctions", "FunctionName")?,
            page_size: Some(50)),
    })
}
