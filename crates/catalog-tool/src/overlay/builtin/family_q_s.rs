use super::super::model_defer::DiagnosticFormat;
use super::{NameError, ServiceOverlay};
use construction::Policy;

mod construction;
mod coverage_plans;
mod routing_plans;
mod securityhub;
mod tag_plans;

macro_rules! policies {
    ($($name:literal {
        $(calls [$($call:expr),* $(,)?];)?
        $(selectors [$($selector:ident),* $(,)?];)?
        $(tags [$($tag:ident),* $(,)?];)?
        $(adjust [$($adjustment:expr),* $(,)?];)?
        rules { $($kind:ident $key:ident => $value:tt;)* }
    })+) => {
        pub(super) const ENTRIES: &[super::Policy] = &[$(super::Policy {
            name: $name,
            inventory: &[$($($call),*)?],
            selectors: &[$($(stringify!($selector)),*)?],
            tags: &[$($(stringify!($tag)),*)?],
            adjustments: &[$($($adjustment),*)?],
            rules: &[$(policies!(@$kind $key => $value)),*],
        }),+];
    };
    (@defer $operation:ident => $reason:literal) => {
        super::construction::Rule::Defer(stringify!($operation), $reason)
    };
    (@deny $class:ident => [$($op:ident),+ $(,)?]) => {
        super::construction::Rule::Deny($crate::classes::DenyReason::$class, &[$(stringify!($op)),+])
    };
}

macro_rules! catalog {
    ($($group:ident),+ $(,)?) => {
        $(mod $group;)+
        fn policies() -> impl Iterator<Item = &'static Policy> {
            [$($group::ENTRIES),+].into_iter().flatten()
        }
    };
}

catalog![
    q_services,
    r_services,
    s3_services,
    sagemaker_services,
    service_management,
    systems_management,
];

pub(super) fn model_deferrals()
-> impl Iterator<Item = (&'static str, &'static [&'static str], DiagnosticFormat)> {
    policies().flat_map(|policy| {
        [
            (
                policy.name,
                policy.selectors,
                DiagnosticFormat::RequiredSelectors,
            ),
            (policy.name, policy.tags, DiagnosticFormat::TagObservation),
        ]
        .into_iter()
        .filter(|(_, names, _)| !names.is_empty())
    })
}

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    policies()
        .map(Policy::build)
        .map(|service| tag_plans::apply(coverage_plans::apply(routing_plans::apply(service?)?)?))
        .collect()
}

#[cfg(test)]
mod tests;
