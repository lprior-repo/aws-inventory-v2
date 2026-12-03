mod services {
pub(crate) mod networkflowmonitor;
pub(crate) mod networkmanager;
pub(crate) mod networkmonitor;
pub(crate) mod notifications;
pub(crate) mod notificationscontacts;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"networkflowmonitor" => services::networkflowmonitor::supports(operation),
"networkmanager" => services::networkmanager::supports(operation),
"networkmonitor" => services::networkmonitor::supports(operation),
"notifications" => services::notifications::supports(operation),
"notificationscontacts" => services::notificationscontacts::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"networkflowmonitor" => services::networkflowmonitor::invoke(context, operation, input).await,
"networkmanager" => services::networkmanager::invoke(context, operation, input).await,
"networkmonitor" => services::networkmonitor::invoke(context, operation, input).await,
"notifications" => services::notifications::invoke(context, operation, input).await,
"notificationscontacts" => services::notificationscontacts::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
