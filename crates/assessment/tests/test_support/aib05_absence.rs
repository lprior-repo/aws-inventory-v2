use super::*;
use inventory_assessment::snapshot::s02::SweepCompletion;

#[test]
fn catalog_complete_census_keeps_absent_signed_spend_unresolved_after_successful_consumer_call()
-> Result<(), Box<dyn Error>> {
    let catalog = catalog()?;
    let observed = endpoint(ID)?;
    let key = observed.resource_key()?;
    let observation = Observation::new(
        key.clone(),
        observation_record(ID)?,
        &Exclusions::none(),
        None,
    )?;
    let entries = [EndpointEvidence::new(&observation, &[])];
    let expected = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot_bytes = inventory_committed_fixture::committed_snapshot_with_catalog_sweep(
        &entries,
        &catalog,
        &expected.catalog_digest,
        2,
        SweepCompletion::Complete,
        ScopeOutcome::Complete,
    )?;
    let snapshot = snap::open(&expected, &snapshot_bytes)?;
    let inventory = CompleteInventory::open(&expected, &catalog, &snapshot_bytes, &entries)?;

    with_complete_scoped_graph(|graph, index, nodes| {
        let mut accepted = row(42, ID, "Usage", "2.0000000000");
        accepted.bill_billing_period_start_date = Some("1970-01-01T00:00:00Z");
        accepted.usage_start = Some("1970-01-01T00:00:00Z");
        accepted.usage_end = Some("1970-01-01T00:00:00.001Z");
        let accepted_rows = [accepted];
        let accepted_exports = [BillExport::new("complete-census-success", &accepted_rows)];
        let accepted_bill = reconcile_bill_exports(&accepted_exports)?;
        let accepted_report = attribute_reconciliation_with_inventory(
            &accepted_bill,
            &catalog,
            graph,
            index,
            &snapshot,
            &inventory,
            InventoryFreshness::new(EpochMillis::new(2)?, 0),
        )?;
        assert_eq!(accepted_report.matched_count(), 1);
        assert_eq!(accepted_report.unresolved_count(), 0);
        assert_eq!(accepted_report.line_count(), 1);
        assert_eq!(
            accepted_report.inventory_generation(),
            Some(snapshot.generation())
        );
        assert_eq!(accepted_report.totals().len(), 1);
        assert_eq!(
            accepted_report.totals()[0].net().scaled_units(),
            20_000_000_000
        );
        assert!(matches!(
            accepted_report.contributions()[0].attribution(),
            Attribution::Matched(resource) if nodes.first() == Some(resource)
        ));
        let accepted_spend = aggregate_attributed_gpu_sagemaker(&accepted_report)?;
        let accepted_total = accepted_spend
            .totals()
            .first()
            .ok_or("missing accepted consumer total")?;
        assert_eq!(accepted_total.spend().scaled_units(), 20_000_000_000);
        let accepted_source = accepted_total
            .sources()
            .first()
            .ok_or("missing accepted consumer source")?;
        assert!(matches!(
            accepted_source.attribution(),
            ComputeSpendAttribution::Matched(resource) if nodes.first() == Some(resource)
        ));
        assert_eq!(accepted_source.source_row_number(), Some(42));
        assert_eq!(accepted_source.source_file_index(), Some(0));
        assert_eq!(accepted_source.source_line_index(), Some(0));

        let mut absent = row(43, "i-absent", "Credit", "-0.2300000000");
        absent.bill_billing_period_start_date = Some("1970-01-01T00:00:00Z");
        absent.usage_start = Some("1970-01-01T00:00:00Z");
        absent.usage_end = Some("1970-01-01T00:00:00.001Z");
        let mut second_absent = row(44, "i-absent", "Credit", "-0.1100000000");
        second_absent.bill_billing_period_start_date = Some("1970-01-01T00:00:00Z");
        second_absent.usage_start = Some("1970-01-01T00:00:00Z");
        second_absent.usage_end = Some("1970-01-01T00:00:00.001Z");
        let absent_rows = [absent, second_absent];
        let absent_exports = [BillExport::new("complete-census-absence", &absent_rows)];
        let absent_bill = reconcile_bill_exports(&absent_exports)?;
        let absent_report = attribute_reconciliation_with_inventory(
            &absent_bill,
            &catalog,
            graph,
            index,
            &snapshot,
            &inventory,
            InventoryFreshness::new(EpochMillis::new(2)?, 0),
        )?;
        assert_eq!(absent_report.matched_count(), 0);
        assert_eq!(absent_report.unresolved_count(), 2);
        assert_eq!(
            absent_report.inventory_generation(),
            Some(snapshot.generation())
        );
        assert_eq!(absent_report.totals().len(), 1);
        assert_eq!(
            absent_report.totals()[0].net().scaled_units(),
            -3_400_000_000
        );
        let absent_contribution = absent_report
            .contributions()
            .first()
            .ok_or("missing absent source contribution")?;
        assert_eq!(absent_contribution.source_row_number(), 43);
        assert_eq!(absent_contribution.source_file_index(), 0);
        assert_eq!(absent_contribution.source_line_index(), 0);
        assert_eq!(absent_contribution.amount().scaled_units(), -2_300_000_000);
        assert_eq!(
            absent_contribution.attribution(),
            &Attribution::Unresolved(UnresolvedReason::NoResourceMatch)
        );
        let absent_spend = aggregate_attributed_gpu_sagemaker(&absent_report)?;
        assert_eq!(absent_spend.line_count(), 2);
        assert_eq!(absent_spend.totals().len(), 1);
        let absent_total = absent_spend
            .totals()
            .first()
            .ok_or("missing unresolved consumer total")?;
        assert_eq!(absent_total.spend().scaled_units(), -3_400_000_000);
        assert_eq!(absent_total.sources().len(), 2);
        let mut future = row(45, "i-absent", "Credit", "-0.1700000000");
        future.bill_billing_period_start_date = Some("1970-01-01T00:00:00Z");
        future.usage_start = Some("1970-01-01T00:00:00.002Z");
        future.usage_end = Some("1970-01-01T00:00:00.003Z");
        let future_rows = [future];
        let future_exports = [BillExport::new("future-census-absence", &future_rows)];
        let future_bill = reconcile_bill_exports(&future_exports)?;
        let future_report = attribute_reconciliation_with_inventory(
            &future_bill,
            &catalog,
            graph,
            index,
            &snapshot,
            &inventory,
            InventoryFreshness::new(EpochMillis::new(3)?, 1),
        )?;
        assert_unresolved_consumer_retains(
            &future_report,
            -1_700_000_000,
            UnresolvedReason::IncompleteNeighborhood,
        )?;

        let absent_source = absent_total
            .sources()
            .first()
            .ok_or("missing unresolved consumer source")?;
        assert_eq!(absent_source.source_row_number(), Some(43));
        assert_eq!(absent_source.source_file_index(), Some(0));
        assert_eq!(absent_source.source_line_index(), Some(0));
        assert_eq!(absent_source.amount().scaled_units(), -2_300_000_000);
        assert_eq!(
            absent_source.attribution(),
            ComputeSpendAttribution::Unresolved(UnresolvedReason::NoResourceMatch)
        );
        let second_absent_source = absent_total
            .sources()
            .get(1)
            .ok_or("missing second unresolved consumer source")?;
        assert_eq!(second_absent_source.source_row_number(), Some(44));
        assert_eq!(second_absent_source.source_file_index(), Some(0));
        assert_eq!(second_absent_source.source_line_index(), Some(1));
        assert_eq!(second_absent_source.amount().scaled_units(), -1_100_000_000);
        assert_eq!(
            second_absent_source.attribution(),
            ComputeSpendAttribution::Unresolved(UnresolvedReason::NoResourceMatch)
        );

        let incomplete_bytes = inventory_committed_fixture::committed_snapshot_with_catalog_sweep(
            &entries,
            &catalog,
            &expected.catalog_digest,
            2,
            SweepCompletion::Incomplete,
            ScopeOutcome::Complete,
        )?;
        let incomplete_snapshot = snap::open(&expected, &incomplete_bytes)?;
        let incomplete_inventory =
            CompleteInventory::open(&expected, &catalog, &incomplete_bytes, &entries)?;
        let incomplete_report = attribute_reconciliation_with_inventory(
            &absent_bill,
            &catalog,
            graph,
            index,
            &incomplete_snapshot,
            &incomplete_inventory,
            InventoryFreshness::new(EpochMillis::new(2)?, 0),
        )?;
        assert_eq!(
            incomplete_report.inventory_generation(),
            Some(incomplete_snapshot.generation())
        );
        assert_unresolved_consumer_retains(
            &incomplete_report,
            -3_400_000_000,
            UnresolvedReason::IncompleteNeighborhood,
        )?;

        let failed_bytes = inventory_committed_fixture::committed_snapshot_with_catalog_sweep(
            &entries,
            &catalog,
            &expected.catalog_digest,
            2,
            SweepCompletion::Incomplete,
            ScopeOutcome::Failed,
        )?;
        let failed_snapshot = snap::open(&expected, &failed_bytes)?;
        let failed_inventory =
            CompleteInventory::open(&expected, &catalog, &failed_bytes, &entries)?;
        let failed_report = attribute_reconciliation_with_inventory(
            &absent_bill,
            &catalog,
            graph,
            index,
            &failed_snapshot,
            &failed_inventory,
            InventoryFreshness::new(EpochMillis::new(2)?, 0),
        )?;
        assert_unresolved_consumer_retains(
            &failed_report,
            -3_400_000_000,
            UnresolvedReason::IncompleteNeighborhood,
        )?;
        let stale_report = attribute_reconciliation_with_inventory(
            &absent_bill,
            &catalog,
            graph,
            index,
            &snapshot,
            &inventory,
            InventoryFreshness::new(EpochMillis::new(3)?, 0),
        )?;
        assert_unresolved_consumer_retains(
            &stale_report,
            -3_400_000_000,
            UnresolvedReason::IncompleteNeighborhood,
        )?;
        Ok(())
    })
}

fn assert_unresolved_consumer_retains(
    report: &AttributionReport<'_, '_, '_>,
    expected_amount: i128,
    expected_reason: UnresolvedReason,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(report.matched_count(), 0);
    assert_eq!(report.unresolved_count(), report.line_count());
    assert_eq!(report.totals().len(), 1);
    assert_eq!(report.totals()[0].net().scaled_units(), expected_amount);
    assert!(report.contributions().iter().all(|contribution| {
        contribution.attribution() == &Attribution::Unresolved(expected_reason)
    }));
    let consumer = aggregate_attributed_gpu_sagemaker(report)?;
    assert_eq!(consumer.line_count(), report.line_count());
    assert_eq!(consumer.totals().len(), 1);
    let total = consumer.totals().first().ok_or("missing consumer total")?;
    assert_eq!(total.spend().scaled_units(), expected_amount);
    assert_eq!(total.sources().len(), report.line_count());
    for (index, (source, contribution)) in total
        .sources()
        .iter()
        .zip(report.contributions())
        .enumerate()
    {
        assert_eq!(source.input_index(), index);
        assert_eq!(source.amount(), contribution.amount());
        assert_eq!(
            source.source_row_number(),
            Some(contribution.source_row_number())
        );
        assert_eq!(
            source.source_file_index(),
            Some(contribution.source_file_index())
        );
        assert_eq!(
            source.source_line_index(),
            Some(contribution.source_line_index())
        );
        assert_eq!(
            source.attribution(),
            ComputeSpendAttribution::Unresolved(expected_reason)
        );
    }
    Ok(())
}
