mod services {
pub(crate) mod license_manager_linux_subscriptions;
pub(crate) mod license_manager_user_subscriptions;
pub(crate) mod lightsail;
pub(crate) mod location;
pub(crate) mod lookoutequipment;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"license-manager-linux-subscriptions" => services::license_manager_linux_subscriptions::supports(operation),
"license-manager-user-subscriptions" => services::license_manager_user_subscriptions::supports(operation),
"lightsail" => services::lightsail::supports(operation),
"location" => services::location::supports(operation),
"lookoutequipment" => services::lookoutequipment::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"license-manager-linux-subscriptions" => services::license_manager_linux_subscriptions::invoke(context, operation, input).await,
"license-manager-user-subscriptions" => services::license_manager_user_subscriptions::invoke(context, operation, input).await,
"lightsail" => services::lightsail::invoke(context, operation, input).await,
"location" => services::location::invoke(context, operation, input).await,
"lookoutequipment" => services::lookoutequipment::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
