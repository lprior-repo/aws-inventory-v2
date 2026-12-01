use super::{CallablePlan, DecodedResponse, Response, SweepError};
use aws_wire::response::{ResponseContext, errors};

mod messages;

pub(super) enum ValidatedResponse {
    Page(Response),
    Absent(String),
}

impl ValidatedResponse {
    pub(super) fn decode(
        self,
        plan: &CallablePlan<'_>,
        emulator_numeric_timestamps: bool,
    ) -> Result<DecodedResponse, SweepError> {
        match self {
            Self::Page(response) => {
                super::decode_response(plan, response, emulator_numeric_timestamps)
            }
            Self::Absent(reason) => Err(SweepError::Absent(reason)),
        }
    }
}

pub(super) fn classify(
    plan: &CallablePlan<'_>,
    error: errors::ServiceError,
    context: ResponseContext<'_>,
    account: &str,
    region: &str,
) -> Result<ValidatedResponse, inventory_engine::limiter::ApiError> {
    let service = plan.service_name();
    let operation = plan.operation_name();
    let outcome = error
        .code
        .as_deref()
        .filter(|_| {
            context.status.is_client_error()
                && context.status != http::StatusCode::TOO_MANY_REQUESTS
        })
        .and_then(|code| verdict(service, operation, code, context, account, region));
    match outcome {
        Some(Verdict::Absent) => Ok(ValidatedResponse::Absent(error.to_string())),
        Some(Verdict::Unsupported) => Err(inventory_engine::limiter::ApiError::UnsupportedType(
            error.to_string(),
        )),
        Some(Verdict::Denied) => Err(inventory_engine::limiter::ApiError::Denied(
            error.to_string(),
        )),
        None => Err(super::classify_service(error, context.status)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Absent,
    Unsupported,
    Denied,
}

fn verdict(
    service: &str,
    operation: &str,
    code: &str,
    context: ResponseContext<'_>,
    account: &str,
    region: &str,
) -> Option<Verdict> {
    if known(service, operation, code) {
        return (!errors::header_body_codes_disagree(context)).then_some(Verdict::Absent);
    }
    if unsupported_code(service, operation, code) {
        return Some(Verdict::Unsupported);
    }
    messages::verdict(service, operation, code, context, account, region)
}

fn unsupported_code(service: &str, operation: &str, code: &str) -> bool {
    match service {
        "ec2" => {
            matches!(
                operation,
                "DescribeCapacityBlocks" | "DescribeCapacityBlockStatus"
            ) && code == "Unsupported"
        }
        "codeguru-security" => {
            operation == "ListScans" && code == "FeatureNoLongerAvailableException"
        }
        _ => false,
    }
}

fn known(service: &str, operation: &str, code: &str) -> bool {
    match service {
        "iam" => operation == "GetLoginProfile" && code == "NoSuchEntity",
        "organizations" => organization(operation, code),
        "drs" | "mgn" => code == "UninitializedAccountException",
        "compute-optimizer" | "compute-optimizer-automation" => code == "OptInRequiredException",
        "ec2" => {
            operation == "DescribeSpotDatafeedSubscription"
                && code == "InvalidSpotDatafeed.NotFound"
        }
        "resource-explorer-2" => operation == "GetIndex" && code == "ResourceNotFoundException",
        "s3-control" => {
            matches!(
                operation,
                "GetAccessGrantsInstance" | "ListAccessGrants" | "ListAccessGrantsLocations"
            ) && code == "AccessGrantsInstanceNotExistsError"
        }
        _ => false,
    }
}

fn organization(operation: &str, code: &str) -> bool {
    match code {
        "AWSOrganizationsNotInUseException" => true,
        "ResourcePolicyNotFoundException" => operation == "DescribeResourcePolicy",
        "AccountNotRegisteredException" => operation == "ListDelegatedServicesForAccount",
        "EffectivePolicyNotFoundException" => operation == "DescribeEffectivePolicy",
        _ => false,
    }
}

#[cfg(test)]
mod tests;
