#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::query::q05::{
    AnalyticalInputs, AnalyticalResult, CostRow, OwnerDisposition, OwnershipRow, PeriodId,
    ResourceRow, SourceProvenance, query_analytical_rows,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use std::error::Error;
use tokio_util::sync::CancellationToken;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn key(index: usize) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse(if index % 2 == 0 {
            "123456789012"
        } else {
            "210987654321"
        })?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(&format!("id-{index}"))?,
    })
}

fn provenance<'a>(index: usize, labels: &'a [&'a str]) -> TestResult<SourceProvenance<'a>> {
    let label = labels
        .get(index)
        .ok_or("bounded provenance label missing")?;
    Ok(SourceProvenance::new("generated", label)?)
}

fn generated_owner_case(resource_count: usize) -> TestResult {
    const LABELS: &[&str] = &["src0", "src1", "src2", "src3", "src4", "src5", "src6"];
    let selected = PeriodId::parse("2026-01")?;
    let later = PeriodId::parse("2026-02")?;
    let keys: Vec<_> = (0..resource_count).map(key).collect::<TestResult<_>>()?;
    let unmatched: Vec<_> = (resource_count..resource_count + 2)
        .map(key)
        .collect::<TestResult<_>>()?;
    let resources: Vec<_> = keys
        .iter()
        .enumerate()
        .map(|(index, key)| Ok(ResourceRow::new(key, provenance(index, LABELS)?)))
        .collect::<TestResult<_>>()?;
    let owners: Vec<_> = (0..resource_count + 2)
        .map(|index| {
            let resource = if index < resource_count {
                keys.get(index).ok_or("generated owner key missing")?
            } else {
                unmatched
                    .get(index - resource_count)
                    .ok_or("generated unmatched owner key missing")?
            };
            Ok(OwnershipRow {
                resource,
                period: if index % 2 == 0 { selected } else { later },
                disposition: OwnerDisposition::Unknown,
                provenance: provenance(index, LABELS)?,
            })
        })
        .collect::<TestResult<_>>()?;
    let result = query_analytical_rows(
        &resources,
        AnalyticalInputs {
            ownership: &owners,
            relationships: &[],
            costs: &[],
            changes: &[],
            findings: &[],
            coverage: &[],
        },
        selected,
        &CancellationToken::new(),
    )?;
    let selected_count = (0..resource_count + 2)
        .filter(|index| index % 2 == 0)
        .count();
    let matched_count = (0..resource_count).filter(|index| index % 2 == 0).count();
    assert_eq!(result.selected_ownership_count, selected_count);
    assert_eq!(result.matched_ownership_count, matched_count);
    let expected_unmatched: Vec<_> = owners
        .iter()
        .filter(|owner| owner.period == selected && !keys.contains(owner.resource))
        .collect();
    assert_eq!(result.unmatched_ownership, expected_unmatched);
    Ok(())
}

fn generated_cost_case(resource_count: usize) -> TestResult {
    const LABELS: &[&str] = &["src0", "src1", "src2", "src3", "src4", "src5", "src6"];
    let selected = PeriodId::parse("2026-01")?;
    let later = PeriodId::parse("2026-02")?;
    let keys: Vec<_> = (0..resource_count).map(key).collect::<TestResult<_>>()?;
    let unmatched: Vec<_> = (resource_count..resource_count + 2)
        .map(key)
        .collect::<TestResult<_>>()?;
    let resources: Vec<_> = keys
        .iter()
        .enumerate()
        .map(|(index, key)| Ok(ResourceRow::new(key, provenance(index, LABELS)?)))
        .collect::<TestResult<_>>()?;
    let costs: Vec<_> = (0..resource_count + 2)
        .map(|index| {
            let resource = if index < resource_count {
                keys.get(index).ok_or("generated resource missing")?
            } else {
                unmatched
                    .get(index - resource_count)
                    .ok_or("generated unmatched spend missing")?
            };
            Ok(CostRow {
                resource,
                period: if index >= resource_count || index % 2 == 0 {
                    selected
                } else {
                    later
                },
                amount: inventory_assessment::prices::p01::Money::new(
                    i128::try_from(index)?,
                    inventory_assessment::prices::p01::Currency::USD,
                ),
                provenance: provenance(index, LABELS)?,
            })
        })
        .collect::<TestResult<_>>()?;
    let result = query_analytical_rows(
        &resources,
        AnalyticalInputs {
            ownership: &[],
            relationships: &[],
            costs: &costs,
            changes: &[],
            findings: &[],
            coverage: &[],
        },
        selected,
        &CancellationToken::new(),
    )?;
    assert_generated_cost_results(&keys, &unmatched, &costs, selected, &result)
}

fn assert_generated_cost_results<'a>(
    keys: &'a [ResourceKey],
    unmatched: &'a [ResourceKey],
    costs: &'a [CostRow<'a>],
    selected: PeriodId<'a>,
    result: &AnalyticalResult<'a>,
) -> TestResult {
    assert_eq!(result.resources.len(), keys.len());
    let expected_matches = (0..keys.len()).filter(|index| index % 2 == 0).count();
    assert_eq!(
        result
            .resources
            .iter()
            .filter(|row| row.cost.is_some())
            .count(),
        expected_matches
    );
    assert_eq!(result.unmatched_spend.len(), 2);
    for index in 0..keys.len() {
        let row = result
            .resources
            .get(index)
            .ok_or("resource result order changed")?;
        let resource = keys.get(index).ok_or("oracle resource key missing")?;
        assert_eq!(row.resource, resource);
        assert_eq!(row.period, selected);
        let expected = if index % 2 == 0 {
            Some(i128::try_from(index)?)
        } else {
            None
        };
        assert_eq!(row.cost.map(|cost| cost.amount.scaled_units()), expected);
    }
    for (index, spend) in result.unmatched_spend.iter().enumerate() {
        let source_index = keys.len() + index;
        let resource = unmatched
            .get(index)
            .ok_or("independent unmatched key missing")?;
        let cost = costs
            .get(source_index)
            .ok_or("unmatched source cost missing")?;
        assert_eq!(spend.resource, resource);
        assert_eq!(cost.resource, resource);
        assert_eq!(spend.period, selected);
        assert_eq!(spend.amount.scaled_units(), i128::try_from(source_index)?);
    }
    Ok(())
}

#[test]
fn bounded_generated_relations_match_independent_key_period_oracles() -> TestResult {
    for resource_count in 0..=5 {
        generated_owner_case(resource_count)?;
        generated_cost_case(resource_count)?;
    }
    Ok(())
}
