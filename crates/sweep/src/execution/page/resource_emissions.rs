mod descriptor;
use descriptor::Descriptor;

use super::{PageParts, PageRequest, WorkLease, assembly, rows};
use crate::{SweepError, record, resource_projection};
use futures_util::{StreamExt, TryStreamExt, stream};
use inventory_core::{
    catalog::runtime::{
        CallablePlan, ContextSource, IdentityChoicePlan, IdentityFieldPlan, IdentityLeafPlan,
        IdentityPlan, ResourceEmissionPlan,
    },
    inventory::{DiscoveryContext, DiscoveryFrame},
    record::{Record, RecordView},
};

pub(super) async fn additional(
    context: &assembly::Context<'_, '_>,
    lease: &WorkLease,
    plan: &CallablePlan<'_>,
    response: &Record,
    request: &PageRequest,
    ancestry: &DiscoveryContext,
) -> Result<PageParts, SweepError> {
    let projected = projected_ancestry(lease, plan, response, request, ancestry)?;
    let ancestry_ref = projected.as_ref().unwrap_or(ancestry);
    collect_additional(context, lease, plan, (response, request), ancestry_ref).await
}

async fn collect_additional(
    context: &assembly::Context<'_, '_>,
    lease: &WorkLease,
    plan: &CallablePlan<'_>,
    (response, request): (&Record, &PageRequest),
    ancestry: &DiscoveryContext,
) -> Result<PageParts, SweepError> {
    stream::iter(plan.resource_emissions().iter().skip(1))
        .map(Ok::<_, SweepError>)
        .try_fold(
            (PageParts::default(), 0),
            |(mut parts, mut tags), emission| async move {
                let next =
                    descriptor(context, lease, plan, emission, response, request, ancestry).await?;
                assembly::append(&mut parts, next, &mut tags)?;
                Ok((parts, tags))
            },
        )
        .await
        .map(|(parts, _)| parts)
}

fn projected_ancestry(
    lease: &WorkLease,
    plan: &CallablePlan<'_>,
    response: &Record,
    request: &PageRequest,
    ancestry: &DiscoveryContext,
) -> Result<Option<DiscoveryContext>, SweepError> {
    if !plan
        .resource_emissions()
        .iter()
        .skip(1)
        .any(|emission| needs_current(emission.identity(), plan))
    {
        return Ok(None);
    }
    let frame = emitter_frame(lease, plan, response, request)?;
    ancestry
        .push(frame)
        .map(Some)
        .map_err(|_| SweepError::Operation("emitter ancestry exceeds bounds"))
}

fn emitter_frame(
    lease: &WorkLease,
    plan: &CallablePlan<'_>,
    response: &Record,
    request: &PageRequest,
) -> Result<DiscoveryFrame, SweepError> {
    DiscoveryFrame::project(
        &inventory_core::inventory::DiscoveryFrameIdentity {
            service: lease.scope().service().clone(),
            operation: lease.scope().operation().clone(),
            ordinal: 0,
            branch: None,
        },
        plan.context_projection(),
        response,
        &request.record,
        &request.record,
    )
    .map_err(|_| SweepError::Operation("reviewed emitter response projection failed"))
}

async fn descriptor(
    context: &assembly::Context<'_, '_>,
    lease: &WorkLease,
    plan: &CallablePlan<'_>,
    emission: &ResourceEmissionPlan,
    response: &Record,
    request: &PageRequest,
    ancestry: &DiscoveryContext,
) -> Result<PageParts, SweepError> {
    Descriptor::new(context, lease, plan, emission, request, ancestry)
        .collect(response)
        .await
}

fn selected<'a>(
    emission: &ResourceEmissionPlan,
    raw: Vec<RecordView<'a>>,
) -> Result<Vec<RecordView<'a>>, SweepError> {
    raw.into_iter()
        .map(|row| match emission.projection() {
            Some(projection) => {
                resource_projection::project_with(projection, &row).map(RecordView::from)
            }
            None => Ok(row),
        })
        .and_then(|row| {
            if emission.kind().as_str() == "AWS::Lambda::Version" {
                crate::execution::lambda::version_row(emission.identity(), row)
            } else {
                Ok(Some(row))
            }
        })
        .filter_map(|row| match row {
            Ok(Some(row)) => Some(Ok(row)),
            Ok(None) => None,
            Err(error) => Some(Err(error)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consumer_fixture;
    use inventory_core::{
        catalog::runtime::RuntimeCatalog,
        record::{FieldId, Key, RecordRead, Value, ValueRef},
    };
    use std::collections::BTreeMap;

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    #[test]
    fn additional_lambda_version_emission_drops_latest_and_retains_published() -> TestResult {
        let compiled = consumer_fixture::compile("lambda", "2015-03-31", &["ListFunctions"])?;
        let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
        let plan = catalog
            .lookup("lambda", "ListFunctions")
            .ok_or("ListFunctions absent")?;
        let emission = plan
            .resource_emissions()
            .iter()
            .find(|emission| emission.kind().as_str() == "AWS::Lambda::Version")
            .ok_or("function_versions emission absent")?;
        let field = FieldId::new(
            compiled
                .fields
                .id("FunctionArn")
                .ok_or("FunctionArn absent")?
                .value(),
        )?;
        let row = |qualifier: &str| -> TestResult<Record> {
            let arn =
                format!("arn:aws:lambda:us-east-1:123456789012:function:example:{qualifier}");
            Ok(Record::encode(&Value::Map(BTreeMap::from([(
                Key::Field(field),
                Value::Text(arn),
            )]))?)?)
        };
        let latest = row("$LATEST")?;
        let published = row("7")?;
        let selected = selected(emission, vec![latest.into(), published.into()])?;
        assert_eq!(selected.len(), 1);
        assert!(matches!(
            selected[0].root().get_field(field)?,
            Some(ValueRef::Text(arn)) if arn.ends_with(":7")
        ));
        Ok(())
    }
}

fn needs_current(identity: &IdentityPlan, plan: &CallablePlan<'_>) -> bool {
    let fields = |fields: &[IdentityFieldPlan]| {
        fields.iter().any(|field|
        matches!(field, IdentityFieldPlan::Context { service, operation, source, .. }
            if service.as_ref() == plan.service_name() && operation.as_ref() == plan.operation_name()
                && *source != ContextSource::SelectedItem))
    };
    let leaf = |leaf: &IdentityLeafPlan| matches!(leaf, IdentityLeafPlan::Fields(values) if fields(values));
    match identity {
        IdentityPlan::CorrelatedKey(values) => fields(values),
        IdentityPlan::Choice(IdentityChoicePlan::PreferArn { fallback, .. }) => leaf(fallback),
        IdentityPlan::Choice(IdentityChoicePlan::Discriminated(branches)) => {
            branches.iter().any(|branch| leaf(&branch.identity))
        }
        IdentityPlan::Arn(_)
        | IdentityPlan::Template(_)
        | IdentityPlan::Key(_)
        | IdentityPlan::MapArn { .. } => false,
    }
}
