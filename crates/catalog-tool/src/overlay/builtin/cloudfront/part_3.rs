use super::super::lowering::{cursor, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "ListConnectionFunctions" => plan!(
            Enumerate Account "ConnectionFunctions", keys(&["Id"])?, cursor("Marker", "NextMarker")?,
            fixed: [
                    (path("MaxItems")?, FixedValue::Integer(100)),
                    (path("Stage")?, FixedValue::String("DEVELOPMENT".to_owned())),
                ]
                .into_iter()
                .collect(),
            exclude_from_hash: vec![path("LastModifiedTime")?]),
    })
}
