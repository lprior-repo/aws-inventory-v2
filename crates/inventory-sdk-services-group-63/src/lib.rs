mod services {
pub(crate) mod socialmessaging;
pub(crate) mod sqs;
pub(crate) mod ssm;
pub(crate) mod ssm_contacts;
pub(crate) mod ssm_incidents;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"socialmessaging" => services::socialmessaging::supports(operation),
"sqs" => services::sqs::supports(operation),
"ssm" => services::ssm::supports(operation),
"ssm-contacts" => services::ssm_contacts::supports(operation),
"ssm-incidents" => services::ssm_incidents::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"socialmessaging" => services::socialmessaging::invoke(context, operation, input).await,
"sqs" => services::sqs::invoke(context, operation, input).await,
"ssm" => services::ssm::invoke(context, operation, input).await,
"ssm-contacts" => services::ssm_contacts::invoke(context, operation, input).await,
"ssm-incidents" => services::ssm_incidents::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
