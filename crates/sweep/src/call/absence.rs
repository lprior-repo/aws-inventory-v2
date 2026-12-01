use super::{CallablePlan, DecodedResponse, SweepError};
use http::StatusCode;
use inventory_engine::limiter::ApiError;
use inventory_sdk_runtime::{header_body_codes_disagree, Page, SdkServiceError};

mod messages;

pub(super) enum ValidatedResponse {
    Page(Page),
    Absent(String),
}

impl ValidatedResponse {
    pub(super) fn decode(
        self,
        _plan: &CallablePlan<'_>,
        _emulator_numeric_timestamps: bool,
    ) -> Result<DecodedResponse, SweepError> {
        match self {
            Self::Page(page) => Ok(DecodedResponse {
                record: page.record,
                headers: page.headers,
                http_version: page.http_version,
            }),
            Self::Absent(reason) => Err(SweepError::Absent(reason)),
        }
    }
}

pub(super) fn classify(
    plan: &CallablePlan<'_>,
    error: SdkServiceError,
    account: &str,
    region: &str,
) -> Result<ValidatedResponse, ApiError> {
    let service = plan.service_name();
    let operation = plan.operation_name();
    let outcome = error
        .service_code
        .as_deref()
        .filter(|_| {
            error.status.is_some_and(|status| {
                status.is_client_error() && status != StatusCode::TOO_MANY_REQUESTS
            })
        })
        .and_then(|code| verdict(service, operation, code, &error, account, region));
    match outcome {
        Some(Verdict::Absent) => Ok(ValidatedResponse::Absent(error.message)),
        Some(Verdict::Unsupported) => Err(ApiError::UnsupportedType(error.message)),
        Some(Verdict::Denied) => Err(ApiError::Denied(error.message)),
        None => Err(error.into_api_error()),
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
    error: &SdkServiceError,
    account: &str,
    region: &str,
) -> Option<Verdict> {
    if known(service, operation, code) {
        return (!header_body_codes_disagree(error)).then_some(Verdict::Absent);
    }
    if unsupported_code(service, operation, code) {
        return Some(Verdict::Unsupported);
    }
    messages::verdict(service, operation, code, &error.message, account, region)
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
