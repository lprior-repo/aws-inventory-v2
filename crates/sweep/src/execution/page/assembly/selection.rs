use super::*;
use inventory_core::{catalog::runtime::IdentityPlan, record::ValueRef};

pub(super) struct Chunk {
    pub(super) ordinals: [usize; ROWS_PER_CHECKPOINT],
    pub(super) items: Vec<inventory_core::record::Record>,
    pub(super) raw_count: usize,
}

impl Chunk {
    fn new() -> Self {
        Self {
            ordinals: [0; ROWS_PER_CHECKPOINT],
            items: Vec::new(),
            raw_count: 0,
        }
    }
}

pub(super) fn select(
    page: &page::Page<'_, '_>,
    selected: &mut impl Iterator<Item = Result<inventory_core::record::Record, SweepError>>,
    offset: usize,
) -> Result<Chunk, SweepError> {
    let mut chunk = Chunk::new();
    let mut retained = chunk.ordinals.iter_mut();
    selected
        .by_ref()
        .take(ROWS_PER_CHECKPOINT)
        .enumerate()
        .try_for_each(|(ordinal, row)| {
            chunk.raw_count = add_ordinal(chunk.raw_count, 1)?;
            let Some(row) = resource_projection::select_item(
                page.plan,
                page.branch,
                row?,
                &page.request.record,
                &page.response.record,
            )?
            else {
                return Ok::<_, SweepError>(());
            };
            if provider_catalog_item(page, &row)? {
                return Ok(());
            }
            if record::nested_foreign_owned(&row, page.plan.items(), page.context.account)? {
                return Ok(());
            }
            if record::foreign_owned(
                &row,
                page.plan.identity(),
                &record::IdentityContext {
                    account: page.context.account,
                    region: &page.request.region,
                },
                Some(&page.request.record),
            )? {
                return Ok(());
            }
            let ordinal = add_ordinal(offset, ordinal)?;
            *retained.next().ok_or(SweepError::Operation(
                "discovery item ordinal exceeds bound",
            ))? = ordinal;
            if chunk.items.is_empty() {
                chunk.items.try_reserve(ROWS_PER_CHECKPOINT)?;
            }
            chunk.items.push(row);
            Ok(())
        })?;
    Ok(chunk)
}

fn provider_catalog_item(
    page: &page::Page<'_, '_>,
    row: &inventory_core::record::Record,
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
