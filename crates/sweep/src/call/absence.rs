use super::{CallablePlan, DecodedResponse, SweepError};
use http::StatusCode;
use inventory_engine::limiter::ApiError;
use inventory_sdk_runtime::{Page, SdkServiceError, header_body_codes_disagree};

mod messages;

pub(super) enum ValidatedResponse {
    Page(Page),
    Absent(String),
}

impl ValidatedResponse {
    pub(super) fn decode(self) -> Result<DecodedResponse, SweepError> {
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
    child_target: bool,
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
        .and_then(|code| verdict(service, operation, code, &error, account, region))
        .or_else(|| child_target_missing(child_target, &error).then_some(Verdict::Absent));
    match outcome {
        Some(Verdict::Absent) => Ok(ValidatedResponse::Absent(error.message)),
        Some(Verdict::Unsupported) => Err(ApiError::UnsupportedType(error.message)),
        Some(Verdict::Denied) => Err(ApiError::Denied(error.message)),
        Some(Verdict::Prerequisite) => Err(ApiError::Prerequisite(error.message)),
        None => Err(error.into_api_error()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Absent,
    Unsupported,
    Denied,
    Prerequisite,
}

fn verdict(
    service: &str,
    operation: &str,
    code: &str,
    error: &SdkServiceError,
    account: &str,
    region: &str,
) -> Option<Verdict> {
    if header_body_codes_disagree(error) {
        return None;
    }
    if known(service, operation, code) {
        return Some(Verdict::Absent);
    }
    if unsupported_code(service, operation, code) {
        return Some(Verdict::Unsupported);
    }
    messages::verdict(
        service,
        operation,
        code,
        error.service_message(),
        account,
        region,
    )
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

fn child_target_missing(child_target: bool, error: &SdkServiceError) -> bool {
    if !child_target || header_body_codes_disagree(error) {
        return false;
    }
    let Some(status) = error.status else {
        return false;
    };
    if status != StatusCode::NOT_FOUND && status != StatusCode::BAD_REQUEST {
        return false;
    }
    error.service_code.as_deref().is_some_and(target_missing)
}

fn target_missing(code: &str) -> bool {
    let code = short_code(code);
    code == "NoSuchEntity"
        || code == "NoSuchEntityException"
        || code.ends_with("NotFound")
        || code.ends_with("NotFoundException")
        || code.ends_with("NotFoundFault")
}

fn short_code(code: &str) -> &str {
    let name = code.rsplit('#').next().unwrap_or(code);
    name.split([':', ',', ';']).next().unwrap_or(name).trim()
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
        "application-discovery-service" => {
            operation == "DescribeExportConfigurations" && code == "HomeRegionNotSetException"
        }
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
