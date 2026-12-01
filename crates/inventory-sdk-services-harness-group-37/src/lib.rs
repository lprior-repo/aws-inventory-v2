mod services {
pub(crate) mod neptune;
pub(crate) mod neptune_graph;
pub(crate) mod networkflowmonitor;
pub(crate) mod networkmanager;
pub(crate) mod networkmonitor;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"neptune" => services::neptune::supports(operation),
"neptune-graph" => services::neptune_graph::supports(operation),
"networkflowmonitor" => services::networkflowmonitor::supports(operation),
"networkmanager" => services::networkmanager::supports(operation),
"networkmonitor" => services::networkmonitor::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"neptune" => services::neptune::invoke(context, operation, input).await,
"neptune-graph" => services::neptune_graph::invoke(context, operation, input).await,
"networkflowmonitor" => services::networkflowmonitor::invoke(context, operation, input).await,
"networkmanager" => services::networkmanager::invoke(context, operation, input).await,
"networkmonitor" => services::networkmonitor::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
