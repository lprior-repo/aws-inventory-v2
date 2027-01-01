use super::report::Outcome;
use inventory_core::catalog::{Target, runtime::CallablePlan};
use inventory_engine::limiter::{ApiError, RetryKind};
use inventory_sweep::{ChildProbeOutcome, SweepError};
use std::fmt::{self, Write};

pub(super) fn child(plan: &CallablePlan<'_>, result: ChildProbeOutcome) -> Outcome {
    match result {
        ChildProbeOutcome::Called { items, errors } => sampled(plan, items, &errors),
        ChildProbeOutcome::NoParentItems => skip("no parent items", None),
        ChildProbeOutcome::Unbound(error) => {
            let detail = error.and_then(|inner_error| {
                let mut detail = Detail(String::new());
                detail.write_str(&inner_error).ok().map(|()| detail.0)
            });
            skip(
                "no sampled parent item satisfies all bindings and row eligibility",
                detail,
            )
        }
        ChildProbeOutcome::TagEndpointBinding => {
            skip("tag endpoint uses dedicated resource tag binding", None)
        }
        _ => skip("unsupported child evidence", None),
    }
}

fn skip(reason: &'static str, detail: Option<String>) -> Outcome {
    Outcome::SkippedChild { reason, detail }
}

fn sampled(plan: &CallablePlan<'_>, items: u64, errors: &[SweepError]) -> Outcome {
    let hard_failure = errors.iter().find(|error| {
        !matches!(
            error,
            SweepError::Absent(_) | SweepError::Api(ApiError::UnsupportedType(_))
        )
    });
    if let Some(error) = hard_failure {
        return failed(plan, error);
    }
    if items != 0 {
        return Outcome::Items(items);
    }
    errors
        .iter()
        .find(|error| matches!(error, SweepError::Api(ApiError::UnsupportedType(_))))
        .or_else(|| errors.first())
        .map_or(Outcome::Empty, |error| failed(plan, error))
}

pub(super) fn failed(plan: &CallablePlan<'_>, error: &SweepError) -> Outcome {
    match detail(plan, error) {
        Ok(detail) => {
            if matches!(error, SweepError::Absent(_)) {
                Outcome::EmptyReason(detail)
            } else if matches!(error, SweepError::Api(ApiError::UnsupportedType(_))) {
                Outcome::Unsupported(detail)
            } else {
                Outcome::Failed {
                    class: class(error),
                    detail,
                }
            }
        }
        Err(failed_error) => Outcome::Failed {
            class: "format",
            detail: failed_error.to_string(),
        },
    }
}

pub(super) fn schedule_detail(error: &SweepError) -> Result<String, fmt::Error> {
    let mut detail = Detail(String::new());
    write!(detail, "{error}")?;
    Ok(detail.0)
}

fn is_response_decode_failure(error: &SweepError) -> bool {
    matches!(
        error,
        SweepError::Api(ApiError::Permanent(message))
            if message.starts_with("response decode failure:")
    )
}

fn detail(plan: &CallablePlan<'_>, error: &SweepError) -> Result<String, fmt::Error> {
    let mut detail = Detail(String::new());
    if (matches!(error, SweepError::Record(_) | SweepError::Build(_))
        || is_response_decode_failure(error))
        && let Some(shape) = output_shape(plan)
    {
        write!(detail, "shape={shape} ")?;
    }
    write!(detail, "{error}")?;
    Ok(detail.0)
}

fn output_shape<'a>(plan: &'a CallablePlan<'_>) -> Option<&'a str> {
    match plan.operation().output().ok()? {
        Target::Shape(index) => plan.service().shape(index).ok()??.name().ok(),
        Target::Prelude(name) => Some(name),
        _ => None,
    }
}

fn class(error: &SweepError) -> &'static str {
    match error {
        SweepError::Record(_) | SweepError::Build(_) => "decode",
        SweepError::Api(ApiError::Permanent(message))
            if message.starts_with("response decode failure:") =>
        {
            "decode"
        }
        SweepError::Api(ApiError::EndpointAbsent) => "endpoint_absent",
        SweepError::Api(ApiError::Transient(_))
        | SweepError::Api(ApiError::RetryAfter {
            kind: RetryKind::Transient,
            ..
        }) => "transport",
        SweepError::Api(ApiError::Timeout)
        | SweepError::Api(ApiError::RetryAfter {
            kind: RetryKind::Timeout,
            ..
        }) => "timeout",
        SweepError::Api(ApiError::InvalidConfig(_)) => "credentials",
        SweepError::Api(ApiError::Throttled(_))
        | SweepError::Api(ApiError::RetryAfter {
            kind: RetryKind::Throttled,
            ..
        }) => "throttled",
        SweepError::Api(ApiError::Denied(_)) => "denied",
        SweepError::Api(ApiError::Cancelled) => "cancelled",
        SweepError::Api(ApiError::UnsupportedType(_)) => "protocol",
        SweepError::Api(_) => "api",
        SweepError::Store(_) => "store",
        SweepError::InvalidConfig(_)
        | SweepError::InvalidIdleTimeout { .. }
        | SweepError::InvalidPoolIdlePerHost { .. }
        | SweepError::Inventory(_)
        | SweepError::Allocation(_)
        | SweepError::Catalog(_)
        | SweepError::Model(_)
        | SweepError::Absent(_)
        | SweepError::Operation(_)
        | SweepError::WorkerStart(_)
        | SweepError::WorkerPanicked
        | SweepError::ShutdownIncomplete { .. } => "plan",
        _ => "plan",
    }
}

struct Detail(String);

impl Write for Detail {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        for character in value.chars() {
            let inner_character = if character.is_control() || character.is_whitespace() {
                ' '
            } else {
                character
            };
            if self
                .0
                .len()
                .checked_add(inner_character.len_utf8())
                .is_none_or(|length| length > 1024)
            {
                break;
            }
            self.0.push(inner_character);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
