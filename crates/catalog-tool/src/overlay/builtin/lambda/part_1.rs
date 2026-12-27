use super::super::lowering::{arn, cursor, from_binding, operations, plan};
use super::super::{empty, path};
use crate::overlay::{Identity, IdentityField, NameError, OperationOverlay, OverlayClass, Scope};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "ListAliases" => plan!(Expand Region "Aliases", arn("AliasArn")?, cursor("Marker", "NextMarker")?,
            bind: from_binding("FunctionName", "ListFunctions", "FunctionName")?,
            page_size: Some(50)),
        "ListFunctionEventInvokeConfigs" => plan!(
            Expand Region "FunctionEventInvokeConfigs", arn("FunctionArn")?, cursor("Marker", "NextMarker")?,
            bind: from_binding("FunctionName", "ListFunctions", "FunctionName")?,
            page_size: Some(50)),
        "ListFunctionUrlConfigs" => plan!(Expand Region "FunctionUrlConfigs", Identity::CorrelatedKey(vec![
            IdentityField::Request(path("FunctionName")?),
            IdentityField::Selected(path("FunctionArn")?),
        ]), cursor("Marker", "NextMarker")?,
            bind: from_binding("FunctionName", "ListFunctions", "FunctionName")?,
            page_size: Some(50)),
        "ListFunctionsByCodeSigningConfig" => OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        identity: Some(arn("$")?),
        bind: from_binding("CodeSigningConfigArn", "ListCodeSigningConfigs", "CodeSigningConfigArn")?,
        ..empty()
    },
        "ListProvisionedConcurrencyConfigs" => plan!(
            Expand Region "ProvisionedConcurrencyConfigs", arn("FunctionArn")?, cursor("Marker", "NextMarker")?,
            bind: from_binding("FunctionName", "ListFunctions", "FunctionName")?,
            page_size: Some(50)),
    })
}
