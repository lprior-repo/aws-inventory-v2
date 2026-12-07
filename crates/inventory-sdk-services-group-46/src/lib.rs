mod services {
pub(crate) mod nova_act;
pub(crate) mod oam;
pub(crate) mod observabilityadmin;
pub(crate) mod odb;
pub(crate) mod omics;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"nova-act" => services::nova_act::supports(operation),
"oam" => services::oam::supports(operation),
"observabilityadmin" => services::observabilityadmin::supports(operation),
"odb" => services::odb::supports(operation),
"omics" => services::omics::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"nova-act" => services::nova_act::invoke(context, operation, input).await,
"oam" => services::oam::invoke(context, operation, input).await,
"observabilityadmin" => services::observabilityadmin::invoke(context, operation, input).await,
"odb" => services::odb::invoke(context, operation, input).await,
"omics" => services::omics::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
