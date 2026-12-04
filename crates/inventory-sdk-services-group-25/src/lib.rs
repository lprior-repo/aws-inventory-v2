mod services {
pub(crate) mod elastic_beanstalk;
pub(crate) mod elastic_load_balancing;
pub(crate) mod elastic_load_balancing_v2;
pub(crate) mod elasticache;
pub(crate) mod elasticsearch_service;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"elastic-beanstalk" => services::elastic_beanstalk::supports(operation),
"elastic-load-balancing" => services::elastic_load_balancing::supports(operation),
"elastic-load-balancing-v2" => services::elastic_load_balancing_v2::supports(operation),
"elasticache" => services::elasticache::supports(operation),
"elasticsearch-service" => services::elasticsearch_service::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"elastic-beanstalk" => services::elastic_beanstalk::invoke(context, operation, input).await,
"elastic-load-balancing" => services::elastic_load_balancing::invoke(context, operation, input).await,
"elastic-load-balancing-v2" => services::elastic_load_balancing_v2::invoke(context, operation, input).await,
"elasticache" => services::elasticache::invoke(context, operation, input).await,
"elasticsearch-service" => services::elasticsearch_service::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
