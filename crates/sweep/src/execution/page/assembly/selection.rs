#[cfg(test)]
use super::{
    AccountId, ConsumerIndex, Context, DiscoveryContext, MAX_PAGE_ROWS, PageRequest, PageSource,
    RegionId, RuntimeCatalog, WorkLease, call,
};
use super::{ROWS_PER_CHECKPOINT, SweepError, page, record, resource_projection};
use inventory_core::{
    catalog::runtime::IdentityPlan,
    record::{RecordRead, RecordView, ValueRef},
};

pub(super) struct Chunk<'a> {
    pub(super) ordinals: [usize; ROWS_PER_CHECKPOINT],
    pub(super) items: Vec<RecordView<'a>>,
    pub(super) raw_count: usize,
}

impl Chunk<'_> {
    fn new() -> Self {
        Self {
            ordinals: [0; ROWS_PER_CHECKPOINT],
            items: Vec::new(),
            raw_count: 0,
        }
    }
}

pub(super) fn select<'a>(
    page: &page::Page<'_, '_>,
    selected: &mut impl Iterator<Item = Result<RecordView<'a>, SweepError>>,
    offset: usize,
) -> Result<Chunk<'a>, SweepError> {
    filter_chunk(selected, offset, |row| {
        let Some(present_row) = resource_projection::select_view(
            page.plan,
            page.branch,
            row,
            &page.request.record,
            &page.response.record,
        )?
        else {
            return Ok(None);
        };
        if provider_catalog_item(page, &present_row)? {
            return Ok(None);
        }
        if record::nested_foreign_owned(&present_row, page.plan.items(), page.context.account)? {
            return Ok(None);
        }
        if record::foreign_owned(
            &present_row,
            page.plan.identity(),
            &record::IdentityContext {
                account: page.context.account,
                region: &page.request.region,
            },
            Some(&page.request.record),
        )? {
            return Ok(None);
        }
        if page.bulk_lambda {
            return crate::execution::lambda::function_row(page.plan, present_row);
        }
        if page.plan.kind().as_str() == "AWS::Lambda::Version" {
            return crate::execution::lambda::version_row(page.plan.identity(), present_row);
        }
        Ok(Some(present_row))
    })
}

fn filter_chunk<'a>(
    selected: &mut impl Iterator<Item = Result<RecordView<'a>, SweepError>>,
    offset: usize,
    mut retain: impl FnMut(RecordView<'a>) -> Result<Option<RecordView<'a>>, SweepError>,
) -> Result<Chunk<'a>, SweepError> {
    let mut chunk = Chunk::new();
    let mut retained = chunk.ordinals.iter_mut();
    selected
        .by_ref()
        .take(ROWS_PER_CHECKPOINT)
        .enumerate()
        .try_for_each(|(ordinal, row)| {
            chunk.raw_count = add_ordinal(chunk.raw_count, 1)?;
            let Some(present_row) = retain(row?)? else {
                return Ok::<_, SweepError>(());
            };
            let resolved_ordinal = add_ordinal(offset, ordinal)?;
            *retained.next().ok_or(SweepError::Operation(
                "discovery item ordinal exceeds bound",
            ))? = resolved_ordinal;
            if chunk.items.is_empty() {
                chunk.items.try_reserve(ROWS_PER_CHECKPOINT)?;
            }
            chunk.items.push(present_row);
            Ok(())
        })?;
    Ok(chunk)
}

fn provider_catalog_item(
    page: &page::Page<'_, '_>,
    row: &dyn RecordRead,
) -> Result<bool, SweepError> {
    let service = page.plan.service_name();
    let operation = page.plan.operation_name();
    if !matches!(
        (service, operation),
        ("sagemaker", "ListHubs")
            | ("guardduty", "ListCustomDetectionRules")
            | ("billingconductor", "ListPricingPlans")
    ) {
        return Ok(false);
    }
    let IdentityPlan::Arn(path) = page.plan.identity() else {
        return Ok(false);
    };
    let Some(ValueRef::Text(arn)) = record::path_value(row.root(), path)? else {
        return Ok(false);
    };
    let region = &page.request.region;
    Ok(match service {
        "sagemaker" => record::trusted_arn::is_sagemaker_public_hub(arn, region),
        _ => record::trusted_arn::is_aws_catalog_arn(arn, service, region),
    })
}

pub(super) fn add_ordinal(offset: usize, count: usize) -> Result<usize, SweepError> {
    offset.checked_add(count).ok_or(SweepError::Operation(
        "discovery item ordinal exceeds bound",
    ))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod borrowed_tests;
