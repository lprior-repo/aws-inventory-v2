use super::super::lowering::{cursor, keys, operations, plan};
use super::super::path;
use crate::overlay::{NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeAccountAttributes" => plan!(
            Enumerate Region "AccountQuotas", keys(&["AccountQuotaName"])?, Paginator::None),
        "DescribeBlueGreenDeployments" => plan!(
            Enumerate Region "BlueGreenDeployments", keys(&["BlueGreenDeploymentIdentifier"])?, cursor("Marker", "Marker")?,
            page_size: Some(100),
            tags: Some(path("TagList")?)),
    })
}
