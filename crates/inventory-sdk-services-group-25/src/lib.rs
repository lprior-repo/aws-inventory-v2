mod services {
pub(crate) mod elastic_load_balancing_v2;
pub(crate) mod elasticache;
pub(crate) mod elasticsearch_service;
pub(crate) mod elb_proxy;
pub(crate) mod elementalinference;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"elastic-load-balancing-v2" => services::elastic_load_balancing_v2::supports(operation),
"elasticache" => services::elasticache::supports(operation),
"elasticsearch-service" => services::elasticsearch_service::supports(operation),
"elb-proxy" => services::elb_proxy::supports(operation),
"elementalinference" => services::elementalinference::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"elastic-load-balancing-v2" => services::elastic_load_balancing_v2::invoke(context, operation, input).await,
"elasticache" => services::elasticache::invoke(context, operation, input).await,
"elasticsearch-service" => services::elasticsearch_service::invoke(context, operation, input).await,
"elb-proxy" => services::elb_proxy::invoke(context, operation, input).await,
"elementalinference" => services::elementalinference::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
