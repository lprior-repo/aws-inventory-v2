#[cfg(test)]
mod tests;

mod completion;
mod context_plans;
mod endpoint_plans;
mod rows;

macro_rules! plans {
    ($($operation:ident => $items:literal, $id:ident($key:expr), $query:expr $(, $field:ident: $value:expr)*;)*) => {
        &[$(plans!(@entry super::rows::Row::new(
            stringify!($operation), $items, super::rows::IdentitySpec::$id($key), $query
        ) $(, $field: $value)*)),*]
    };
    (@entry $base:expr) => { $base };
    (@entry $base:expr, $($field:ident: $value:expr),+) => {
        super::rows::Row { $($field: $value,)+ ..$base }
    };
}

macro_rules! reviewed_service {
    ($name:literal, $rows:expr; $($kind:ident $(($detail:expr))? => $names:literal;)+) => {
        pub(super) fn overlay() -> Result<super::ServiceOverlay, super::NameError> {
            super::reviewed(
                $name,
                super::rows::compiled($rows)?,
                &[$(($names, super::Policy::$kind $(($detail))?)),+],
            )
        }
    };
}

mod tag_plans;
mod taxsettings;
mod textract;
mod timestream_influxdb;
mod transcribe;
mod transcribe_streaming;
mod transfer;
mod translate;
mod trustedadvisor;
mod uxc;
mod verifiedpermissions;
mod voice_id;
mod vpc_lattice;
mod waf;
mod wafv2;
mod wellarchitected;
mod wickr;
mod wisdom;
mod workdocs;
mod workmail;
mod workmailmessageflow;
mod workspaces;
mod workspaces_instances;
mod workspaces_thin_client;
mod workspaces_web;
mod xray;

use super::lowering::{deferred as defer, denied as deny};
use super::{lowering, name, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Identity, MemberPath, NameError, OperationOverlay, OverlayClass, Paginator, Scope,
    ServiceOverlay,
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    completion::apply(tag_plans::apply(context_plans::apply(
        endpoint_plans::apply(vec![
            taxsettings::overlay()?,
            textract::overlay()?,
            timestream_influxdb::overlay()?,
            timestream_query()?,
            timestream_write()?,
            transcribe::overlay()?,
            transcribe_streaming::overlay()?,
            transfer::overlay()?,
            translate::overlay()?,
            trustedadvisor::overlay()?,
            uxc::overlay()?,
            verifiedpermissions::overlay()?,
            voice_id::overlay()?,
            vpc_lattice::overlay()?,
            waf::overlay()?,
            waf::regional_overlay()?,
            wafv2::overlay()?,
            wellarchitected::overlay()?,
            wickr::overlay()?,
            wisdom::overlay()?,
            workdocs::overlay()?,
            workmail::overlay()?,
            workmailmessageflow::overlay()?,
            workspaces::overlay()?,
            workspaces_instances::overlay()?,
            workspaces_thin_client::overlay()?,
            workspaces_web::overlay()?,
            xray::overlay()?,
        ])?,
    )?)?)
}

fn paths(values: &[&str]) -> Result<Vec<MemberPath>, NameError> {
    lowering::members(path, values)
}

pub(super) fn token(input: &str, output: &str) -> Result<Paginator, NameError> {
    lowering::token(path, input, output)
}

fn inventory(
    items: &str,
    identity: Identity,
    paginator: Paginator,
    scope: Scope,
) -> Result<OperationOverlay, NameError> {
    lowering::operation(OverlayClass::Enumerate, scope, items, identity, paginator)
}

pub(super) fn bind(
    operation: &mut OperationOverlay,
    input: &str,
    parent: &str,
    field: &str,
) -> Result<(), NameError> {
    operation.class = Some(OverlayClass::Expand);
    let (resolved_input, binding) = lowering::from_entry(path, path, input, parent, field)?;
    operation.bind.insert(resolved_input, binding);
    Ok(())
}

pub(super) const TAG_ONLY_DEFERRED: &str = "Tag-only response omits the resource identity; the runtime does not yet merge bound-parent identity into complete tag-only observations.";

pub(super) const AGGREGATE_DEFERRED: &str = "The documented response is aggregate, reference, operational history, or a singleton without an exact returned resource identity; it is not an executable resource enumeration.";

pub(super) enum Policy {
    Mutating,
    Content,
    Secret,
    ReferenceData,
    Missing(&'static str),
    Aggregate,
    TagOnly,
    Custom(&'static str),
}

impl Policy {
    pub(super) fn compile(&self) -> OperationOverlay {
        match self {
            Self::Mutating => deny(DenyReason::Mutating),
            Self::Content => deny(DenyReason::Content),
            Self::Secret => deny(DenyReason::Secret),
            Self::ReferenceData => deny(DenyReason::ReferenceData),
            Self::Missing(fields) => defer(&format!(
                "Missing executable inventory binding for {fields}: required parent identifiers or request predicates are not present together in a reviewed enumeration item."
            )),
            Self::Aggregate => defer(AGGREGATE_DEFERRED),
            Self::TagOnly => defer(TAG_ONLY_DEFERRED),
            Self::Custom(reason) => defer(reason),
        }
    }
}

fn reviewed(
    key: &str,
    mut operations: Vec<(&'static str, OperationOverlay)>,
    rules: &[(&'static str, Policy)],
) -> Result<ServiceOverlay, NameError> {
    operations.extend(rules.iter().flat_map(|(names, policy)| {
        names
            .split_whitespace()
            .map(move |name| (name, policy.compile()))
    }));
    super::service(key, operations)
}

const CELL_ENDPOINT_DEFERRED: &str = "This service requires discovered cell endpoints; the current endpoint transport cannot execute required endpoint discovery.";

fn timestream_query() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "timestream-query",
        Vec::new(),
        &[
            (
                "CancelQuery CreateScheduledQuery DeleteScheduledQuery TagResource UntagResource UpdateAccountSettings UpdateScheduledQuery",
                Policy::Mutating,
            ),
            ("DescribeEndpoints", Policy::ReferenceData),
            ("DescribeScheduledQuery Query", Policy::Content),
            (
                "DescribeAccountSettings ExecuteScheduledQuery ListScheduledQueries ListTagsForResource PrepareQuery",
                Policy::Custom(CELL_ENDPOINT_DEFERRED),
            ),
        ],
    )
}

fn timestream_write() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "timestream-write",
        Vec::new(),
        &[
            (
                "CreateBatchLoadTask CreateDatabase CreateTable DeleteDatabase DeleteTable ResumeBatchLoadTask TagResource UntagResource UpdateDatabase UpdateTable WriteRecords",
                Policy::Mutating,
            ),
            ("DescribeEndpoints", Policy::ReferenceData),
            (
                "DescribeBatchLoadTask DescribeDatabase DescribeTable ListBatchLoadTasks ListDatabases ListTables ListTagsForResource",
                Policy::Custom(CELL_ENDPOINT_DEFERRED),
            ),
        ],
    )
}
