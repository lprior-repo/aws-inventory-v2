use super::super::lowering::{keys, operations, plan};
use crate::overlay::{NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "GetCallerIdentity" => plan!(Enumerate Account "$", keys(&["Account"])?, Paginator::None),
    })
}
