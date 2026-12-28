mod policy;

macro_rules! decision_groups {
    ($($action:ident $(($reason:expr))? => [$($op:ident),+ $(,)?],)*) => {
        &[$(super::policy::Group::$action(&[$(stringify!($op)),+] $(, $reason)?)),*]
    };
}

macro_rules! inventory {
    ($scope:ident $op:expr, $items:expr, $tokens:tt, $kind:ident[$id:literal $(, $field:literal)* $(,)?] $(, $option:ident: $value:expr)* $(,)?) => {
        inventory!($scope $op, $items, inventory!(@identity $kind $id), $tokens,
            &[$id $(, $field)*] $(, $option: $value)*)
    };
    (@identity Arn $field:literal) => { Id::Arn($field) };
    (@identity Key $field:literal) => { Id::Key(&[$field]) };
    ($scope:ident $op:expr, $items:expr, $id:expr, $tokens:tt, $query:expr
        $(, tags: $tags:expr)? $(, bindings: $bindings:expr)? $(, fixed: $fixed:expr)?
        $(, exclude: $exclude:expr)? $(, page: $size:expr)? $(,)?) => {
        Resource {
            operation: $op, items: $items, id: $id, scope: $crate::overlay::Scope::$scope,
            tokens: inventory!(@tokens $tokens), query: $query,
            tags: inventory!(@optional $($tags)?),
            bindings: inventory!(@slice $($bindings)?), fixed: inventory!(@slice $($fixed)?),
            excluded: inventory!(@slice $($exclude)?), page_size: inventory!(@optional $($size)?),
        }
    };
    (@slice $value:expr) => { $value };
    (@slice) => { &[] };
    (@optional $value:expr) => { Some($value) };
    (@optional) => { None };
    (@tokens Next) => { Some(("NextToken", "NextToken")) };
    (@tokens LowerNext) => { Some(("nextToken", "nextToken")) };
    (@tokens Page) => { Some(("pageToken", "nextPageToken")) };
    (@tokens Marker) => { Some(("Marker", "Marker")) };
    (@tokens None) => { None };
    (@tokens ($input:literal, $output:literal)) => { Some(($input, $output)) };
}

macro_rules! services {
    ($($name:tt { $($policy:tt)* })+) => {
        pub(super) const SERVICES: &[super::Build] = &[$(services!(@build $name { $($policy)* })),+];
    };
    (@build $module:ident {}) => { super::$module::overlay };
    (@build $service:literal { calls [$($scope:ident $operation:ident ($($plan:tt)*)),+ $(,)?] $($decisions:tt)* }) => {
        || {
            const RESOURCES: &[Resource] = &[$(inventory!($scope stringify!($operation), $($plan)*)),+];
            super::policy::compile($service, decision_groups! { $($decisions)* }, RESOURCES)
        }
    };
    (@build $service:literal { $($decisions:tt)* }) => {
        || super::policy::compile($service, decision_groups! { $($decisions)* }, &[])
    };
}

use crate::overlay::{NameError, ServiceOverlay};

type Build = fn() -> Result<ServiceOverlay, NameError>;

mod lakeformation_to_location;
mod license_manager;
mod lookout_to_mwaa;
mod marketplace_agreement;
mod medical_imaging;
mod neptune_to_outposts;
mod notifications;
mod opensearchserverless;
mod partner_to_proton;
mod proton;

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    [
        lakeformation_to_location::SERVICES,
        lookout_to_mwaa::SERVICES,
        neptune_to_outposts::SERVICES,
        partner_to_proton::SERVICES,
    ]
    .into_iter()
    .flatten()
    .map(|build| build())
    .collect()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod consumer_tests;
