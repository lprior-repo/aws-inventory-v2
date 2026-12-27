use super::super::lowering::{arn, cursor, operations, plan};
use super::super::path;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeTenantDatabases" => plan!(
            Enumerate Region "TenantDatabases", arn("TenantDatabaseARN")?, cursor("Marker", "Marker")?,
            exclude_response_members: vec![path("TenantDatabases.PendingModifiedValues.MasterUserPassword")?]),
    })
}
