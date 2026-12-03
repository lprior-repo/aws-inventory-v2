mod services {
pub(crate) mod backup_gateway;
pub(crate) mod backupsearch;
pub(crate) mod batch;
pub(crate) mod bcm_dashboards;
pub(crate) mod bcm_data_exports;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"backup-gateway" => services::backup_gateway::supports(operation),
"backupsearch" => services::backupsearch::supports(operation),
"batch" => services::batch::supports(operation),
"bcm-dashboards" => services::bcm_dashboards::supports(operation),
"bcm-data-exports" => services::bcm_data_exports::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"backup-gateway" => services::backup_gateway::invoke(context, operation, input).await,
"backupsearch" => services::backupsearch::invoke(context, operation, input).await,
"batch" => services::batch::invoke(context, operation, input).await,
"bcm-dashboards" => services::bcm_dashboards::invoke(context, operation, input).await,
"bcm-data-exports" => services::bcm_data_exports::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
