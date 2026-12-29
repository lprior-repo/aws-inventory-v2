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

use inventory_assessment::{
    ownership::u02::OwnerId,
    prices::p01::{Currency, Money},
    query::q05::{
        AnalyticalInputs, CostRow, JoinError, OwnerDisposition, OwnershipRow, PeriodId,
        ResourceRow, SourceProvenance, query_analytical_rows,
    },
};
use std::error::Error;
use tokio_util::sync::CancellationToken;

#[path = "../test_support/tests_mqr_support.rs"]
mod tests_mqr_support;
use tests_mqr_support::ec2_resource as resource;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn provenance(id: &str) -> TestResult<SourceProvenance<'_>> {
    Ok(SourceProvenance::new("fixture", id)?)
}

#[test]
fn public_analytical_query_clears_unmatched_spend_and_recovers() -> TestResult {
    let key = resource("i-1")?;
    let unmatched_key = resource("i-9")?;
    let period = PeriodId::parse("2026-01")?;
    let owner = OwnerId::parse("team-a")?;
    let ownership = [OwnershipRow {
        resource: &key,
        period,
        disposition: OwnerDisposition::Owned(&owner),
        provenance: provenance("owner")?,
    }];
    let costs = [
        CostRow {
            resource: &key,
            period,
            amount: Money::new(12_340, Currency::USD),
            provenance: provenance("matched-cost")?,
        },
        CostRow {
            resource: &unmatched_key,
            period,
            amount: Money::new(1_234, Currency::USD),
            provenance: provenance("unmatched-cost")?,
        },
    ];
    let resources = [ResourceRow::new(&key, provenance("resource")?)];
    let first = query_analytical_rows(
        &resources,
        AnalyticalInputs {
            ownership: &ownership,
            relationships: &[],
            costs: &costs,
            changes: &[],
            findings: &[],
            coverage: &[],
        },
        period,
        &CancellationToken::new(),
    )?;
    let joined = first.resources.first().ok_or("joined resource missing")?;
    assert_eq!(joined.resource, &key);
    assert_eq!(joined.period, period);
    assert_eq!(
        joined.cost.map(|row| row.amount.scaled_units()),
        Some(12_340)
    );
    assert_eq!(
        joined.ownership.map(|row| row.disposition),
        Some(OwnerDisposition::Owned(&owner))
    );
    assert_eq!(first.unmatched_spend.len(), 1);

    let first_owner = ownership
        .first()
        .copied()
        .ok_or("accepted owner row missing")?;
    let duplicate_owners = [first_owner, first_owner];
    let rejected = query_analytical_rows(
        &resources,
        AnalyticalInputs {
            ownership: &duplicate_owners,
            relationships: &[],
            costs: &costs,
            changes: &[],
            findings: &[],
            coverage: &[],
        },
        period,
        &CancellationToken::new(),
    );
    assert_eq!(rejected, Err(JoinError::OwnerCardinality));

    let matched_costs = costs.get(..1).ok_or("matched cost row missing")?;
    let recovered = query_analytical_rows(
        &resources,
        AnalyticalInputs {
            ownership: &ownership,
            relationships: &[],
            costs: matched_costs,
            changes: &[],
            findings: &[],
            coverage: &[],
        },
        period,
        &CancellationToken::new(),
    )?;
    let fresh_row = recovered
        .resources
        .first()
        .ok_or("recovered resource missing")?;
    assert_eq!(fresh_row.resource, &key);
    assert_eq!(fresh_row.period, period);
    assert_eq!(
        fresh_row.cost.map(|row| row.amount.scaled_units()),
        Some(12_340)
    );
    assert!(recovered.unmatched_spend.is_empty());
    Ok(())
}
