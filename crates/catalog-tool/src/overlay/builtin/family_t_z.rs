#[cfg(test)]
mod tests;

mod completion;
mod context_plans;
mod endpoint_plans;
mod extra_plans;
mod tag_plans;
mod taxsettings;
mod textract;
mod textract_plans_1;
mod timestream_influxdb;
mod transcribe;
mod transcribe_plans_1;
mod transcribe_streaming;
mod transfer;
mod transfer_plans_1;
mod transfer_plans_2;
mod translate;
mod translate_plans_1;
mod trustedadvisor;
mod uxc;
mod verifiedpermissions;
mod verifiedpermissions_plans_1;
mod voice_id;
mod vpc_lattice;
mod vpc_lattice_plans_1;
mod vpc_lattice_plans_2;
mod waf;
mod wafv2;
mod wellarchitected;
mod wellarchitected_plans_1;
mod wickr;
mod wickr_plans_1;
mod wisdom;
mod wisdom_plans_1;
mod workdocs;
mod workmail;
mod workmail_plans_1;
mod workmailmessageflow;
mod workspaces;
mod workspaces_instances;
mod workspaces_instances_plans_1;
mod workspaces_plans_1;
mod workspaces_thin_client;
mod workspaces_thin_client_plans_1;
mod workspaces_web;
mod xray;
mod xray_plans_1;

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

fn keyed_listing(
    items: &str,
    key: &str,
    queryable: &[&str],
) -> Result<OperationOverlay, NameError> {
    let mut operation = inventory(
        items,
        Identity::Key(paths(&[key])?),
        token("NextToken", "NextToken")?,
        Scope::Region,
    )?;
    operation.queryable = paths(queryable)?;
    Ok(operation)
}

pub(super) fn regional_arn(items: &str, arn: &str) -> Result<OperationOverlay, NameError> {
    inventory(
        items,
        Identity::Arn(path(arn)?),
        Paginator::None,
        Scope::Region,
    )
}

pub(super) fn bind(
    operation: &mut OperationOverlay,
    input: &str,
    parent: &str,
    field: &str,
) -> Result<(), NameError> {
    operation.class = Some(OverlayClass::Expand);
    let (input, binding) = lowering::from_entry(path, path, input, parent, field)?;
    operation.bind.insert(input, binding);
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
    fn compile(&self) -> OperationOverlay {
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
