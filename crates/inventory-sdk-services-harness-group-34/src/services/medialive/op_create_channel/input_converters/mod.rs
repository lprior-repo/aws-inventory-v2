pub(super) fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

mod part_000;
pub(crate) use part_000::*;
mod part_001;
pub(crate) use part_001::*;
mod part_002;
pub(crate) use part_002::*;
