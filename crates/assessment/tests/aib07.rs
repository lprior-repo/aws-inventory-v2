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

use aib07_publication::{
    assert_extensions_round_trip, assert_published_coverage, assert_published_report,
    assert_published_totals,
};
use inventory_assessment::evidence::edge::{NativeAuthorityEvidence, ScopeEvidence};
use inventory_assessment::evidence::view::ViewBuilder;
use inventory_assessment::finance::annualized_cost::{
    FxRate, FxRateVerifier, ObservationWindow, RegionalFxRateInput,
};
use inventory_assessment::finance::attribution_coverage::{
    AttributionCoverageError, AttributionCoverageInput, AttributionCoverageSource,
    AttributionCoverageState, assess_attribution_coverage,
};
use inventory_assessment::finance::bill::{
    BillCalculationStatus, BillError, BillFile, reconcile_bill,
};
use inventory_assessment::finance::cur_attribution::attribute_reconciliation;
use inventory_assessment::finance::cur_line::BillingPeriod;
use inventory_assessment::finance::cur2_adapter::{
    Cur2AdapterError, Cur2ExportRow, FieldState, RequiredField, adapt_cur2_row,
};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::prices::p01::{Currency, Money};
use inventory_assessment::report::json::{
    decode as decode_assessment_json, encode as encode_assessment_json,
};
use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s05::{
    CodecError, Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope,
};
use inventory_assessment::snapshot::s06::{AuthoritySnapshot, RecordOutcome};
use inventory_core::catalog::runtime::{RelationTargetMode, RuntimeCatalog};
use inventory_core::inventory::{EdgeSource, Observation, ScopeOutcome};
use inventory_core::record::{Exclusions, FieldId, KeyRef, Record, RecordBuilder, ValueRef};
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, TestRunner};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::error::Error;

const CATALOG: &[u8] = include_bytes!("../../../catalog/aws-api.catalog");
const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KIND: &str = "AWS::EC2::Instance";
const RESOURCE_ID: &str = "i-0123456789abcdef0";
const EVIDENCE_KEYS: &[&str] = &["coverage-aib07"];

#[path = "test_support/aib07_publication.rs"]
mod aib07_publication;
#[path = "../test_support/census.rs"]
mod census;

fn cur_row<'data>(
    row_number: usize,
    resource_id: Option<&'data str>,
    amount: &'data str,
) -> Cur2ExportRow<'data> {
    Cur2ExportRow {
        row_number,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some(ACCOUNT),
        usage_account: Some(ACCOUNT),
        region: Some(REGION),
        service: Some("AmazonEC2"),
        usage: Some("BoxUsage:m7i.large"),
        usage_start: Some("2026-01-05T00:00:00Z"),
        usage_end: Some("2026-01-05T01:00:00Z"),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id,
        bedrock_model: None,
    }
}

fn reference_target<'a>(endpoint: Endpoint<'a>) -> Result<Reference<'a>, CodecError> {
    Reference::new(
        &ReferenceScope::new(endpoint.account(), endpoint.region(), endpoint.kind()),
        RelationTargetMode::SelectedFields,
        &[101],
        "billing-target",
        &[endpoint.kind()],
    )
}

fn endpoint_observation(endpoint: Endpoint<'_>) -> Result<Observation, Box<dyn Error>> {
    let record = billing_target_record()?;
    Ok(Observation::new(
        endpoint.resource_key()?,
        record,
        &Exclusions::none(),
        None,
    )?)
}

fn billing_target_record() -> Result<Record, Box<dyn Error>> {
    let mut record = RecordBuilder::new(4096, 32, 10)?;
    record.begin_map(None)?;
    record.scalar(
        Some(KeyRef::Field(FieldId::new(101)?)),
        ValueRef::Text("billing-target"),
    )?;
    record.end()?;
    Ok(record.finish()?)
}

fn evidence_frame(
    kind: SectionKind,
    count: u32,
    offset: usize,
    bytes: &[u8],
) -> Result<SectionFrame, Box<dyn Error>> {
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count,
        offset: u64::try_from(offset)?,
        length: u64::try_from(bytes.len())?,
        digest: Sha256::digest(bytes).into(),
    })
}

#[allow(
    clippy::as_conversions,
    reason = "SectionKind has stable repr(u8) discriminants"
)]
fn native_census_file(
    entries: &[EndpointEvidence<'_>],
    authority: &AuthoritySnapshot<'_>,
) -> Result<(SectionDirectory, Vec<u8>), Box<dyn Error>> {
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        entries,
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut records),
    )?;
    let authority_bytes = authority.encode()?;
    let mut file = vec![0; 256];
    let records_offset = file.len();
    file.extend_from_slice(&records);
    let records_frame = evidence_frame(
        SectionKind::Records,
        u32::try_from(entries.len())?,
        records_offset,
        &records,
    )?;
    let authority_offset = file.len();
    file.extend_from_slice(&authority_bytes);
    let authority_frame = evidence_frame(
        SectionKind::Authority,
        u32::try_from(authority.scopes.len())?,
        authority_offset,
        &authority_bytes,
    )?;
    let directory = SectionDirectory::build(
        (1_u8 << (SectionKind::Records as u8)) | (1_u8 << (SectionKind::Authority as u8)),
        vec![records_frame, authority_frame],
        u64::try_from(file.len())?,
    )?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or("snapshot header exceeds its reserved prefix")?
        .copy_from_slice(&header);
    Ok((directory, file))
}

fn with_complete_graph<T>(
    check: impl FnOnce(
        &RuntimeCatalog<'_>,
        &CanonicalGraph<'_>,
        &inventory_assessment::maps::graph::NeighborhoodAssessmentIndex<'_, '_, '_>,
    ) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    with_graph_coverage(SnapshotCoverage::Complete, check)
}

fn with_graph_coverage<T>(
    coverage: SnapshotCoverage,
    check: impl FnOnce(
        &RuntimeCatalog<'_>,
        &CanonicalGraph<'_>,
        &inventory_assessment::maps::graph::NeighborhoodAssessmentIndex<'_, '_, '_>,
    ) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let endpoint = Endpoint::new(ACCOUNT, REGION, KIND, RESOURCE_ID)?;
    let observation = endpoint_observation(endpoint)?;
    let entries = [EndpointEvidence::new(&observation, &[])];
    let authority = census::complete(1, 1);
    let (directory, file) = native_census_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let outcome = ReferenceOutcome::resolved_with_evidence(
        endpoint,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference_target(endpoint)?,
        endpoint,
        &(&census, EVIDENCE_KEYS),
    )?;
    let nodes = [endpoint.resource_key()?];
    let edges = [outcome];
    let no_findings = [];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage,
        nodes: &nodes,
        edges: &edges,
        evidence: &no_findings,
    })?;
    let outcomes = [ScopeOutcome::Complete];
    let edge = edges.first().ok_or("coverage graph edge is missing")?;
    let scope =
        ScopeEvidence::new(endpoint, 1, &outcomes, edge)?.with_native_authority(&native, 0)?;
    let index = graph.neighborhood_index(std::slice::from_ref(&scope))?;
    let catalog = RuntimeCatalog::from_bytes(CATALOG)?;
    check(&catalog, &graph, &index)
}

fn sum_coverage(
    report: &inventory_assessment::finance::attribution_coverage::AttributionCoverage<'_, '_, '_>,
    currency: Currency,
    select: impl Fn(&inventory_assessment::finance::attribution_coverage::BillKeyCoverage<'_>) -> Money,
) -> Result<Money, Box<dyn Error>> {
    report
        .key_totals()
        .iter()
        .filter(|key| key.observed().currency() == currency)
        .try_fold(Money::new(0, currency), |total, key| {
            Ok(total.checked_add(select(key))?)
        })
}

fn run_bill_case<'data>(
    file_id: &'static str,
    rows: &[Cur2ExportRow<'data>],
    catalog: &RuntimeCatalog<'_>,
    graph: &CanonicalGraph<'_>,
    index: &inventory_assessment::maps::graph::NeighborhoodAssessmentIndex<'_, '_, '_>,
    expected: (AttributionCoverageState, usize, usize, i128, i128, i128),
) -> Result<(), Box<dyn Error>> {
    let file = BillFile::ingest(file_id, rows)?;
    let bill = reconcile_bill(std::slice::from_ref(&file))?;
    let report = attribute_reconciliation(&bill, catalog, graph, index)?;
    let coverage = assess_attribution_coverage(AttributionCoverageInput::Reconciled(&report))?;
    assert!(
        matches!(coverage.source(), AttributionCoverageSource::Reconciled(source) if std::ptr::eq(source, &bill))
    );
    assert_eq!(coverage.source_bill(), Some(&bill));
    assert_eq!(coverage.state(), expected.0);
    assert_published_coverage(&coverage, expected)?;
    assert_eq!(coverage.evidence().observed_lines(), rows.len());
    assert_eq!(coverage.evidence().matched_lines(), expected.1);
    assert_eq!(coverage.evidence().unresolved_lines(), expected.2);
    assert_bill_key_coverage_invariants(&coverage)?;
    assert_eq!(
        sum_coverage(&coverage, Currency::USD, |total| total.matched())?.scaled_units(),
        expected.3
    );
    assert_eq!(
        sum_coverage(&coverage, Currency::USD, |total| total.unresolved())?.scaled_units(),
        expected.4
    );
    assert_eq!(
        sum_coverage(&coverage, Currency::USD, |total| total.observed())?.scaled_units(),
        expected.5
    );
    assert_eq!(
        coverage.source_status(),
        Some(BillCalculationStatus::ProvisionalUnverified)
    );
    assert_eq!(
        coverage.source_qualification(),
        Some(inventory_assessment::finance::bill::BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource)
    );
    assert_eq!(coverage.graph_coverage(), Some(SnapshotCoverage::Complete));
    assert_eq!(
        coverage.is_complete_attribution(),
        Some(expected.0 == AttributionCoverageState::Complete)
    );
    assert!(coverage.source_bill().is_some());
    Ok(())
}

fn assert_bill_key_coverage_invariants(
    coverage: &inventory_assessment::finance::attribution_coverage::AttributionCoverage<'_, '_, '_>,
) -> Result<(), Box<dyn Error>> {
    for key in coverage.key_totals() {
        let evidence = key.evidence();
        assert_eq!(
            evidence
                .matched_lines()
                .checked_add(evidence.unresolved_lines()),
            Some(evidence.observed_lines())
        );
        assert_eq!(key.matched().checked_add(key.unresolved())?, key.observed());
        assert_eq!(
            key.state(),
            if evidence.observed_lines() == 0 {
                AttributionCoverageState::Unknown
            } else if evidence.unresolved_lines() > 0 {
                AttributionCoverageState::Partial
            } else {
                AttributionCoverageState::Complete
            }
        );
    }
    Ok(())
}

fn complete_rows<'data>() -> [Cur2ExportRow<'data>; 2] {
    [
        cur_row(1, Some(RESOURCE_ID), "100"),
        cur_row(2, Some(RESOURCE_ID), "-20"),
    ]
}

fn mixed_currency_rows<'data>() -> [Cur2ExportRow<'data>; 4] {
    let mut eur_matched = cur_row(3, Some(RESOURCE_ID), "40");
    eur_matched.usage = Some("BoxUsage:m7i.xlarge");
    eur_matched.currency = Some("EUR");
    let mut eur_unmatched = cur_row(4, None, "5");
    eur_unmatched.currency = Some("EUR");
    [
        cur_row(1, Some(RESOURCE_ID), "100"),
        cur_row(2, Some(RESOURCE_ID), "-20"),
        eur_matched,
        eur_unmatched,
    ]
}

fn verify_success_adverse_recovery(
    catalog: &RuntimeCatalog<'_>,
    graph: &CanonicalGraph<'_>,
    index: &inventory_assessment::maps::graph::NeighborhoodAssessmentIndex<'_, '_, '_>,
) -> Result<(), Box<dyn Error>> {
    let complete = complete_rows();
    run_bill_case(
        "coverage-success",
        &complete,
        catalog,
        graph,
        index,
        (
            AttributionCoverageState::Complete,
            2,
            0,
            800_000_000_000,
            0,
            800_000_000_000,
        ),
    )?;
    let first = complete
        .first()
        .copied()
        .ok_or("complete coverage fixture is empty")?;
    let adverse = [first, cur_row(3, None, "-20")];
    run_bill_case(
        "coverage-adverse",
        &adverse,
        catalog,
        graph,
        index,
        (
            AttributionCoverageState::Partial,
            1,
            1,
            1_000_000_000_000,
            -200_000_000_000,
            800_000_000_000,
        ),
    )?;
    run_bill_case(
        "coverage-recovery",
        &complete,
        catalog,
        graph,
        index,
        (
            AttributionCoverageState::Complete,
            2,
            0,
            800_000_000_000,
            0,
            800_000_000_000,
        ),
    )
}

fn verify_amount_boundaries(
    catalog: &RuntimeCatalog<'_>,
    graph: &CanonicalGraph<'_>,
    index: &inventory_assessment::maps::graph::NeighborhoodAssessmentIndex<'_, '_, '_>,
) -> Result<(), Box<dyn Error>> {
    let observed_zero = [cur_row(4, Some(RESOURCE_ID), "0")];
    run_bill_case(
        "coverage-zero-line",
        &observed_zero,
        catalog,
        graph,
        index,
        (AttributionCoverageState::Complete, 1, 0, 0, 0, 0),
    )?;
    verify_line_count_boundary(catalog, graph, index)
}

fn verify_line_count_boundary(
    catalog: &RuntimeCatalog<'_>,
    graph: &CanonicalGraph<'_>,
    index: &inventory_assessment::maps::graph::NeighborhoodAssessmentIndex<'_, '_, '_>,
) -> Result<(), Box<dyn Error>> {
    let seven_rows = [
        cur_row(11, Some(RESOURCE_ID), "1"),
        cur_row(12, None, "-2"),
        cur_row(13, Some(RESOURCE_ID), "3"),
        cur_row(14, None, "-4"),
        cur_row(15, Some(RESOURCE_ID), "5"),
        cur_row(16, None, "-6"),
        cur_row(17, Some(RESOURCE_ID), "7"),
    ];
    run_bill_case(
        "coverage-seven-line-adjacent",
        &seven_rows,
        catalog,
        graph,
        index,
        (
            AttributionCoverageState::Partial,
            4,
            3,
            160_000_000_000,
            -120_000_000_000,
            40_000_000_000,
        ),
    )?;
    let eight_rows = [
        cur_row(21, Some(RESOURCE_ID), "1"),
        cur_row(22, None, "-2"),
        cur_row(23, Some(RESOURCE_ID), "3"),
        cur_row(24, None, "-4"),
        cur_row(25, Some(RESOURCE_ID), "0"),
        cur_row(26, None, "5"),
        cur_row(27, Some(RESOURCE_ID), "-6"),
        cur_row(28, None, "7"),
    ];
    run_bill_case(
        "coverage-eight-line-boundary",
        &eight_rows,
        catalog,
        graph,
        index,
        (
            AttributionCoverageState::Partial,
            4,
            4,
            -20_000_000_000,
            60_000_000_000,
            40_000_000_000,
        ),
    )
}

#[test]
fn partial_graph_rejects_stale_complete_report_then_recovers() -> Result<(), Box<dyn Error>> {
    let rejected = with_graph_coverage(SnapshotCoverage::Partial, |catalog, graph, index| {
        let rows = complete_rows();
        let file = BillFile::ingest("coverage-partial-graph", &rows)?;
        let bill = reconcile_bill(std::slice::from_ref(&file))?;
        let report = attribute_reconciliation(&bill, catalog, graph, index)?;
        let coverage = assess_attribution_coverage(AttributionCoverageInput::Reconciled(&report))?;
        assert_eq!(coverage.graph_coverage(), Some(SnapshotCoverage::Partial));
        assert_eq!(coverage.state(), AttributionCoverageState::Partial);
        assert_eq!(coverage.evidence().matched_lines(), 2);
        assert_eq!(coverage.evidence().unresolved_lines(), 0);
        assert_eq!(coverage.key_totals().len(), 1);
        assert_eq!(coverage.is_complete_attribution(), Some(false));
        assert_published_coverage(
            &coverage,
            (
                AttributionCoverageState::Partial,
                2,
                0,
                800_000_000_000,
                0,
                800_000_000_000,
            ),
        )?;
        let period = BillingPeriod::parse("2026-01")?;
        let mut builder = ViewBuilder::new();
        builder.publish_finance_attribution_with_annualization(
            &coverage,
            ObservationWindow::new(period, period),
            FxRate::not_required(),
        )?;
        let encoded = encode_assessment_json(&builder.finish())?;
        let document = decode_assessment_json(&encoded)?;
        let series = document
            .finance_attribution()
            .and_then(|item_report| item_report.get("annualization"))
            .and_then(|annualization| annualization.get("series"))
            .and_then(Value::as_array)
            .ok_or("partial graph annualization series missing")?;
        assert_eq!(series.len(), 1);
        let item = series
            .first()
            .ok_or("partial graph annualization missing")?;
        assert_eq!(
            item.get("kind").and_then(Value::as_str),
            Some("unavailable")
        );
        assert_eq!(
            item.get("reason").and_then(Value::as_str),
            Some("incomplete_window")
        );
        Ok(())
    });
    assert!(matches!(rejected, Ok(())), "{rejected:?}");
    with_complete_graph(|catalog, graph, index| {
        let rows = complete_rows();
        run_bill_case(
            "coverage-graph-recovery",
            &rows,
            catalog,
            graph,
            index,
            (
                AttributionCoverageState::Complete,
                2,
                0,
                800_000_000_000,
                0,
                800_000_000_000,
            ),
        )
    })
}

#[test]
fn finance_publisher_replaces_complete_result_with_immediate_adverse_result()
-> Result<(), Box<dyn Error>> {
    with_complete_graph(|catalog, graph, index| {
        let complete = complete_rows();
        let complete_file = BillFile::ingest("coverage-published-success", &complete)?;
        let complete_bill = reconcile_bill(std::slice::from_ref(&complete_file))?;
        let complete_report = attribute_reconciliation(&complete_bill, catalog, graph, index)?;
        let complete_coverage =
            assess_attribution_coverage(AttributionCoverageInput::Reconciled(&complete_report))?;
        let mut success_builder = ViewBuilder::new();
        success_builder.publish_finance_attribution(&complete_coverage)?;
        let published_view = success_builder.finish();
        let empty_view = ViewBuilder::new().finish();
        let published_success_json = encode_assessment_json(&published_view)?;
        assert_ne!(published_success_json, encode_assessment_json(&empty_view)?);
        assert_ne!(published_view, empty_view);
        assert_eq!(empty_view, ViewBuilder::new().finish());
        let published_success = decode_assessment_json(&published_success_json)?;
        let inner_published_success = published_success
            .finance_attribution()
            .ok_or("complete publication missing")?;
        assert_extensions_round_trip(&decode_assessment_json(&published_success_json)?)?;
        assert_published_report(
            inner_published_success,
            &complete_coverage,
            (
                AttributionCoverageState::Complete,
                2,
                0,
                800_000_000_000,
                0,
                800_000_000_000,
            ),
        )?;

        let mut missing_resource: Value = serde_json::from_str(&published_success_json)?;
        *missing_resource
            .get_mut("finance_attribution")
            .and_then(|value| value.get_mut("keys"))
            .and_then(Value::as_array_mut)
            .and_then(|keys| keys.first_mut())
            .and_then(|key| key.get_mut("resource_id"))
            .ok_or("matched resource ID missing")? = Value::Null;
        assert!(decode_assessment_json(&serde_json::to_string(&missing_resource)?).is_err());

        let first = complete
            .first()
            .copied()
            .ok_or("complete publication fixture is empty")?;
        let adverse = [first, cur_row(3, None, "-20")];
        let adverse_file = BillFile::ingest("coverage-published-adverse", &adverse)?;
        let adverse_bill = reconcile_bill(std::slice::from_ref(&adverse_file))?;
        let adverse_report = attribute_reconciliation(&adverse_bill, catalog, graph, index)?;
        let adverse_coverage =
            assess_attribution_coverage(AttributionCoverageInput::Reconciled(&adverse_report))?;
        let mut builder = ViewBuilder::new();
        builder.publish_finance_attribution(&complete_coverage)?;
        builder.publish_finance_attribution(&adverse_coverage)?;

        let encoded = encode_assessment_json(&builder.finish())?;
        let decoded = decode_assessment_json(&encoded)?;
        let published = decoded
            .finance_attribution()
            .ok_or("published coverage missing")?;
        assert_published_report(
            published,
            &adverse_coverage,
            (
                AttributionCoverageState::Partial,
                1,
                1,
                1_000_000_000_000,
                -200_000_000_000,
                800_000_000_000,
            ),
        )?;
        assert_adverse_publication(published)?;

        let recovery_file = BillFile::ingest("coverage-published-recovery", &complete)?;
        let recovery_bill = reconcile_bill(std::slice::from_ref(&recovery_file))?;
        let recovery_report = attribute_reconciliation(&recovery_bill, catalog, graph, index)?;
        let recovery =
            assess_attribution_coverage(AttributionCoverageInput::Reconciled(&recovery_report))?;
        let mut next_builder = ViewBuilder::new();
        next_builder.publish_finance_attribution(&complete_coverage)?;
        next_builder.publish_finance_attribution(&adverse_coverage)?;
        next_builder.publish_finance_attribution(&recovery)?;
        let recovered = decode_assessment_json(&encode_assessment_json(&next_builder.finish())?)?;
        let inner_recovered = recovered
            .finance_attribution()
            .ok_or("recovered coverage missing")?;
        assert_published_report(
            inner_recovered,
            &recovery,
            (
                AttributionCoverageState::Complete,
                2,
                0,
                800_000_000_000,
                0,
                800_000_000_000,
            ),
        )?;
        Ok(())
    })
}

#[test]
fn finance_publisher_invalidates_complete_result_when_aggregate_overflows()
-> Result<(), Box<dyn Error>> {
    with_complete_graph(|catalog, graph, index| {
        let complete = complete_rows();
        let complete_file = BillFile::ingest("coverage-before-overflow", &complete)?;
        let complete_bill = reconcile_bill(std::slice::from_ref(&complete_file))?;
        let complete_report = attribute_reconciliation(&complete_bill, catalog, graph, index)?;
        let complete_coverage =
            assess_attribution_coverage(AttributionCoverageInput::Reconciled(&complete_report))?;
        let mut builder = ViewBuilder::new();
        builder.publish_finance_attribution(&complete_coverage)?;

        let maximum = "17014118346046923173168730371.5884105727";
        let mut second = cur_row(2, Some(RESOURCE_ID), maximum);
        second.usage = Some("BoxUsage:m7i.xlarge");
        let overflowing = [cur_row(1, Some(RESOURCE_ID), maximum), second];
        let overflowing_file = BillFile::ingest("coverage-aggregate-overflow", &overflowing)?;
        let overflowing_bill = reconcile_bill(std::slice::from_ref(&overflowing_file))?;
        let overflowing_report =
            attribute_reconciliation(&overflowing_bill, catalog, graph, index)?;
        let overflowing_coverage =
            assess_attribution_coverage(AttributionCoverageInput::Reconciled(&overflowing_report))?;
        assert_eq!(overflowing_coverage.key_totals().len(), 2);
        assert!(
            overflowing_coverage
                .key_totals()
                .iter()
                .all(|key| { key.state() == AttributionCoverageState::Complete })
        );
        assert!(overflowing_coverage.totals().is_err());
        assert!(
            builder
                .publish_finance_attribution(&overflowing_coverage)
                .is_err()
        );

        let encoded = encode_assessment_json(&builder.finish())?;
        let decoded = decode_assessment_json(&encoded)?;
        assert!(decoded.finance_attribution().is_none());
        Ok(())
    })
}

#[test]
fn finance_publisher_preserves_mixed_currency_totals_and_recovers_from_overflow()
-> Result<(), Box<dyn Error>> {
    with_complete_graph(|catalog, graph, index| {
        let mixed = mixed_currency_rows();
        let mixed_file = BillFile::ingest("coverage-mixed-currencies", &mixed)?;
        let mixed_bill = reconcile_bill(std::slice::from_ref(&mixed_file))?;
        let mixed_report = attribute_reconciliation(&mixed_bill, catalog, graph, index)?;
        let mixed_coverage =
            assess_attribution_coverage(AttributionCoverageInput::Reconciled(&mixed_report))?;
        assert_eq!(mixed_coverage.evidence().observed_lines(), 4);
        assert_eq!(mixed_coverage.evidence().matched_lines(), 3);
        assert_eq!(mixed_coverage.evidence().unresolved_lines(), 1);

        let totals = mixed_coverage.totals()?;
        assert_eq!(totals.len(), 2);
        let usd = totals
            .iter()
            .find(|total| total.currency() == Currency::USD)
            .ok_or("USD currency total missing")?;
        assert_eq!(usd.state(), AttributionCoverageState::Complete);
        assert_eq!(usd.evidence().observed_lines(), 2);
        assert_eq!(usd.evidence().matched_lines(), 2);
        assert_eq!(usd.evidence().unresolved_lines(), 0);
        assert_eq!(usd.observed(), Money::new(800_000_000_000, Currency::USD));
        assert_eq!(usd.matched(), Money::new(800_000_000_000, Currency::USD));
        assert_eq!(usd.unresolved(), Money::new(0, Currency::USD));

        let eur = totals
            .iter()
            .find(|total| total.currency() == Currency::EUR)
            .ok_or("EUR currency total missing")?;
        assert_eq!(eur.state(), AttributionCoverageState::Partial);
        assert_eq!(eur.evidence().observed_lines(), 2);
        assert_eq!(eur.evidence().matched_lines(), 1);
        assert_eq!(eur.evidence().unresolved_lines(), 1);
        assert_eq!(eur.observed(), Money::new(450_000_000_000, Currency::EUR));
        assert_eq!(eur.matched(), Money::new(400_000_000_000, Currency::EUR));
        assert_eq!(eur.unresolved(), Money::new(50_000_000_000, Currency::EUR));

        let mut builder = ViewBuilder::new();
        builder.publish_finance_attribution(&mixed_coverage)?;
        let decoded = decode_assessment_json(&encode_assessment_json(&builder.finish())?)?;
        let published = decoded
            .finance_attribution()
            .ok_or("mixed-currency publication missing")?;
        assert_published_totals(published, &mixed_coverage)?;
        assert_extensions_round_trip(&decoded)?;

        let maximum = "17014118346046923173168730371.5884105727";
        let mut second_usd = cur_row(2, Some(RESOURCE_ID), maximum);
        second_usd.usage = Some("BoxUsage:m7i.xlarge");
        let mut next_eur = cur_row(3, Some(RESOURCE_ID), "7");
        next_eur.currency = Some("EUR");
        let overflowing = [cur_row(1, Some(RESOURCE_ID), maximum), second_usd, next_eur];
        let overflowing_file = BillFile::ingest("coverage-mixed-overflow", &overflowing)?;
        let overflowing_bill = reconcile_bill(std::slice::from_ref(&overflowing_file))?;
        let overflowing_report =
            attribute_reconciliation(&overflowing_bill, catalog, graph, index)?;
        let overflowing_coverage =
            assess_attribution_coverage(AttributionCoverageInput::Reconciled(&overflowing_report))?;
        assert_eq!(overflowing_coverage.key_totals().len(), 3);
        assert!(
            overflowing_coverage
                .key_totals()
                .iter()
                .all(|key| { key.state() == AttributionCoverageState::Complete })
        );
        assert!(overflowing_coverage.totals().is_err());

        let mut recovery_builder = ViewBuilder::new();
        recovery_builder.publish_finance_attribution(&mixed_coverage)?;
        assert!(
            recovery_builder
                .publish_finance_attribution(&overflowing_coverage)
                .is_err()
        );
        recovery_builder.publish_finance_attribution(&mixed_coverage)?;
        let recovered =
            decode_assessment_json(&encode_assessment_json(&recovery_builder.finish())?)?;
        let inner_recovered = recovered
            .finance_attribution()
            .ok_or("mixed-currency recovery publication missing")?;
        assert_published_totals(inner_recovered, &mixed_coverage)?;
        Ok(())
    })
}

#[test]
fn finance_annualization_replaces_valid_estimate_with_degraded_observed_window()
-> Result<(), Box<dyn Error>> {
    with_complete_graph(|catalog, graph, index| {
        const DATES: [&str; 12] = [
            "2026-01-01T00:00:00Z",
            "2026-02-01T00:00:00Z",
            "2026-03-01T00:00:00Z",
            "2026-04-01T00:00:00Z",
            "2026-05-01T00:00:00Z",
            "2026-06-01T00:00:00Z",
            "2026-07-01T00:00:00Z",
            "2026-08-01T00:00:00Z",
            "2026-09-01T00:00:00Z",
            "2026-10-01T00:00:00Z",
            "2026-11-01T00:00:00Z",
            "2026-12-01T00:00:00Z",
        ];
        let periods = [
            BillingPeriod::parse("2026-01")?,
            BillingPeriod::parse("2026-02")?,
            BillingPeriod::parse("2026-03")?,
            BillingPeriod::parse("2026-04")?,
            BillingPeriod::parse("2026-05")?,
            BillingPeriod::parse("2026-06")?,
            BillingPeriod::parse("2026-07")?,
            BillingPeriod::parse("2026-08")?,
            BillingPeriod::parse("2026-09")?,
            BillingPeriod::parse("2026-10")?,
            BillingPeriod::parse("2026-11")?,
            BillingPeriod::parse("2026-12")?,
        ];
        let window = ObservationWindow::new(
            *periods.first().ok_or("periods missing")?,
            *periods.last().ok_or("periods missing")?,
        );
        let complete_rows: Vec<_> = DATES
            .iter()
            .enumerate()
            .map(|(item_index, date)| {
                let mut row = cur_row(item_index + 1, Some(RESOURCE_ID), "1");
                row.bill_billing_period_start_date = Some(*date);
                row
            })
            .collect();
        let complete_file = BillFile::ingest("annualization-complete", &complete_rows)?;
        let complete_bill = reconcile_bill(std::slice::from_ref(&complete_file))?;
        let complete_report = attribute_reconciliation(&complete_bill, catalog, graph, index)?;
        let complete_coverage =
            assess_attribution_coverage(AttributionCoverageInput::Reconciled(&complete_report))?;
        let mut complete_builder = ViewBuilder::new();
        complete_builder.publish_finance_attribution_with_annualization(
            &complete_coverage,
            window,
            FxRate::not_required(),
        )?;
        let complete_encoded = encode_assessment_json(&complete_builder.finish())?;
        let complete_document = decode_assessment_json(&complete_encoded)?;
        let complete_annualization = complete_document
            .finance_attribution()
            .and_then(|report| report.get("annualization"))
            .and_then(|annualization| annualization.get("series"))
            .and_then(Value::as_array)
            .and_then(|series| series.first())
            .ok_or("complete annualization estimate missing")?;
        assert_eq!(
            complete_annualization.get("kind").and_then(Value::as_str),
            Some("estimate")
        );
        assert_eq!(
            complete_annualization
                .get("annualized_scaled_units")
                .and_then(Value::as_str),
            Some("120000000000")
        );
        let mut tampered_amount: Value = serde_json::from_str(&complete_encoded)?;
        *tampered_amount
            .get_mut("finance_attribution")
            .and_then(|value| value.get_mut("annualization"))
            .and_then(|value| value.get_mut("series"))
            .and_then(Value::as_array_mut)
            .and_then(|series| series.first_mut())
            .and_then(|entry| entry.get_mut("annualized_scaled_units"))
            .ok_or("annualization series estimate missing")? = Value::String("1".to_owned());
        let resolved_tampered_amount = serde_json::to_string(&tampered_amount)?;
        assert!(decode_assessment_json(&resolved_tampered_amount).is_err());
        let mut tampered_currency: Value = serde_json::from_str(&complete_encoded)?;
        *tampered_currency
            .get_mut("finance_attribution")
            .and_then(|value| value.get_mut("annualization"))
            .and_then(|value| value.get_mut("series"))
            .and_then(Value::as_array_mut)
            .and_then(|series| series.first_mut())
            .and_then(|entry| entry.get_mut("annualized_currency"))
            .ok_or("annualization series estimate missing")? = Value::String("EUR".to_owned());
        let resolved_tampered_currency = serde_json::to_string(&tampered_currency)?;
        assert!(decode_assessment_json(&resolved_tampered_currency).is_err());

        let degraded_rows = [complete_rows
            .first()
            .copied()
            .ok_or("complete rows missing")?];
        let degraded_file = BillFile::ingest("annualization-degraded", &degraded_rows)?;
        let degraded_bill = reconcile_bill(std::slice::from_ref(&degraded_file))?;
        let degraded_report = attribute_reconciliation(&degraded_bill, catalog, graph, index)?;
        let degraded_coverage =
            assess_attribution_coverage(AttributionCoverageInput::Reconciled(&degraded_report))?;

        let subset_window = ObservationWindow::new(
            periods.get(1).copied().ok_or("periods missing")?,
            periods.get(10).copied().ok_or("periods missing")?,
        );
        let mut subset_builder = ViewBuilder::new();
        subset_builder.publish_finance_attribution_with_annualization(
            &complete_coverage,
            subset_window,
            FxRate::not_required(),
        )?;
        let subset_document =
            decode_assessment_json(&encode_assessment_json(&subset_builder.finish())?)?;
        let subset_annualization = subset_document
            .finance_attribution()
            .and_then(|report| report.get("annualization"))
            .and_then(|annualization| annualization.get("series"))
            .and_then(Value::as_array)
            .and_then(|series| series.first())
            .ok_or("subset annualization estimate missing")?;
        assert_eq!(
            subset_annualization.get("kind").and_then(Value::as_str),
            Some("estimate")
        );
        assert_eq!(
            subset_annualization
                .get("annualized_scaled_units")
                .and_then(Value::as_str),
            Some("120000000000")
        );
        assert_eq!(
            subset_annualization.get("months").and_then(Value::as_u64),
            Some(10)
        );

        let mut replacement_builder = ViewBuilder::new();
        replacement_builder.publish_finance_attribution_with_annualization(
            &complete_coverage,
            subset_window,
            FxRate::not_required(),
        )?;
        replacement_builder.publish_finance_attribution_with_annualization(
            &degraded_coverage,
            subset_window,
            FxRate::not_required(),
        )?;
        let replacement_document =
            decode_assessment_json(&encode_assessment_json(&replacement_builder.finish())?)?;
        let replacement_annualization = replacement_document
            .finance_attribution()
            .and_then(|report| report.get("annualization"))
            .ok_or("empty replacement annualization missing")?;
        assert_eq!(
            replacement_annualization
                .get("kind")
                .and_then(Value::as_str),
            Some("unavailable")
        );
        assert_eq!(
            replacement_annualization
                .get("reason")
                .and_then(Value::as_str),
            Some("empty_trend")
        );

        let mut builder = ViewBuilder::new();
        builder.publish_finance_attribution_with_annualization(
            &complete_coverage,
            window,
            FxRate::not_required(),
        )?;
        builder.publish_finance_attribution_with_annualization(
            &degraded_coverage,
            window,
            FxRate::not_required(),
        )?;
        let degraded_document =
            decode_assessment_json(&encode_assessment_json(&builder.finish())?)?;
        let degraded_series = degraded_document
            .finance_attribution()
            .and_then(|report| report.get("annualization"))
            .and_then(|annualization| annualization.get("series"))
            .and_then(Value::as_array)
            .ok_or("degraded annualization series missing")?;
        assert_eq!(degraded_series.len(), 1);
        let degraded_entry = degraded_series.first().ok_or("degraded entry missing")?;
        assert_eq!(
            degraded_entry.get("kind").and_then(Value::as_str),
            Some("unavailable")
        );
        assert_eq!(
            degraded_entry.get("reason").and_then(Value::as_str),
            Some("incomplete_window")
        );
        assert!(
            degraded_series
                .iter()
                .all(|entry| { entry.get("kind").and_then(Value::as_str) != Some("estimate") })
        );

        let verifier = FxRateVerifier::new([7; 32]);
        let rate = verifier.seal(&RegionalFxRateInput {
            region: REGION,
            source: Currency::USD,
            destination: Currency::EUR,
            effective_start: *periods.first().ok_or("periods missing")?,
            effective_end: *periods.last().ok_or("periods missing")?,
            exact_decimal: "2",
        })?;
        let rates = [rate];
        let mut converted_builder = ViewBuilder::new();
        converted_builder.publish_finance_attribution_with_annualization(
            &complete_coverage,
            window,
            FxRate::verified(&rates, &verifier),
        )?;
        let converted_document = encode_assessment_json(&converted_builder.finish())?;
        let converted_value: Value = serde_json::from_str(&converted_document)?;
        assert!(
            converted_value
                .get("finance_attribution")
                .and_then(|report| report.get("annualization"))
                .is_none()
        );
        decode_assessment_json(&converted_document)?;
        Ok(())
    })
}

fn assert_adverse_publication(published: &Value) -> Result<(), Box<dyn Error>> {
    let evidence = published
        .get("evidence")
        .ok_or("published evidence missing")?;
    assert_eq!(
        evidence.get("matched_lines").and_then(Value::as_u64),
        Some(1)
    );
    assert_eq!(
        evidence.get("unresolved_lines").and_then(Value::as_u64),
        Some(1)
    );
    assert_eq!(
        published
            .get("complete_attribution")
            .and_then(Value::as_bool),
        Some(false)
    );
    let adverse_key = published
        .get("keys")
        .and_then(Value::as_array)
        .and_then(|keys| {
            keys.iter()
                .find(|key| key.get("resource_id") == Some(&Value::Null))
        })
        .ok_or("unmatched-resource key coverage missing")?;
    assert_eq!(
        adverse_key
            .get("unresolved_scaled_units")
            .and_then(Value::as_str),
        Some("-200000000000")
    );
    Ok(())
}

#[test]
fn graph_attribution_coverage_conserves_signed_lines_across_adverse_recovery()
-> Result<(), Box<dyn Error>> {
    with_complete_graph(|catalog, graph, index| {
        verify_success_adverse_recovery(catalog, graph, index)?;
        verify_amount_boundaries(catalog, graph, index)
    })
}

fn assert_generated_case(
    catalog: &RuntimeCatalog<'_>,
    graph: &CanonicalGraph<'_>,
    index: &inventory_assessment::maps::graph::NeighborhoodAssessmentIndex<'_, '_, '_>,
    first: i32,
    second: i32,
    first_matched: bool,
    second_matched: bool,
) -> Result<(), TestCaseError> {
    let first_text = scaled_amount(first);
    let second_text = scaled_amount(second);
    let rows = [
        cur_row(
            1,
            if first_matched {
                Some(RESOURCE_ID)
            } else {
                Some("i-not-present")
            },
            &first_text,
        ),
        cur_row(
            2,
            if second_matched {
                Some(RESOURCE_ID)
            } else {
                Some("i-not-present")
            },
            &second_text,
        ),
    ];
    let file = BillFile::ingest("coverage-property", &rows)
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    let bill = reconcile_bill(std::slice::from_ref(&file))
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    let attributed = attribute_reconciliation(&bill, catalog, graph, index)
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    let coverage = assess_attribution_coverage(AttributionCoverageInput::Reconciled(&attributed))
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    assert_generated_attribution(&attributed, first_matched, second_matched)?;
    let matched_count = usize::from(first_matched)
        .checked_add(usize::from(second_matched))
        .ok_or_else(|| TestCaseError::fail("matched line count overflowed"))?;
    let unresolved_count = 2_usize
        .checked_sub(matched_count)
        .ok_or_else(|| TestCaseError::fail("matched line count exceeds observed lines"))?;
    prop_assert_eq!(coverage.evidence().observed_lines(), 2);
    prop_assert_eq!(coverage.evidence().matched_lines(), matched_count);
    prop_assert_eq!(coverage.evidence().unresolved_lines(), unresolved_count);
    assert_generated_key_conservation(&coverage)?;
    prop_assert_eq!(
        coverage.state(),
        if unresolved_count == 0 {
            AttributionCoverageState::Complete
        } else {
            AttributionCoverageState::Partial
        },
    );
    assert_generated_amount_conservation(&coverage, first, second, first_matched, second_matched)
}

fn assert_generated_amount_conservation(
    coverage: &inventory_assessment::finance::attribution_coverage::AttributionCoverage<'_, '_, '_>,
    first: i32,
    second: i32,
    first_matched: bool,
    second_matched: bool,
) -> Result<(), TestCaseError> {
    let observed = sum_coverage(coverage, Currency::USD, |total| total.observed())
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    let matched = sum_coverage(coverage, Currency::USD, |total| total.matched())
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    let unresolved = sum_coverage(coverage, Currency::USD, |total| total.unresolved())
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    let source_total = i128::from(first)
        .checked_add(i128::from(second))
        .ok_or_else(|| TestCaseError::fail("source total overflowed"))?;
    let first_matched_total = if first_matched { i128::from(first) } else { 0 };
    let second_matched_total = if second_matched {
        i128::from(second)
    } else {
        0
    };
    let matched_total = first_matched_total
        .checked_add(second_matched_total)
        .ok_or_else(|| TestCaseError::fail("matched total overflowed"))?;
    let unresolved_total = source_total
        .checked_sub(matched_total)
        .ok_or_else(|| TestCaseError::fail("unresolved total overflowed"))?;
    prop_assert_eq!(observed.scaled_units(), source_total);
    prop_assert_eq!(matched.scaled_units(), matched_total);
    prop_assert_eq!(unresolved.scaled_units(), unresolved_total);
    Ok(())
}

fn assert_generated_attribution(
    report: &inventory_assessment::finance::cur_attribution::AttributionReport<'_, '_, '_>,
    first_matched: bool,
    second_matched: bool,
) -> Result<(), TestCaseError> {
    assert_generated_attribution_for_row(report, 1, first_matched)?;
    assert_generated_attribution_for_row(report, 2, second_matched)
}

fn assert_generated_attribution_for_row(
    report: &inventory_assessment::finance::cur_attribution::AttributionReport<'_, '_, '_>,
    row_number: usize,
    expected_matched: bool,
) -> Result<(), TestCaseError> {
    let contribution = report
        .contributions()
        .iter()
        .find(|contribution| contribution.source_row_number() == row_number)
        .ok_or_else(|| TestCaseError::fail("source contribution missing"))?;
    prop_assert_eq!(
        matches!(
            contribution.attribution(),
            inventory_assessment::finance::cur_attribution::Attribution::Matched(_)
        ),
        expected_matched
    );
    Ok(())
}

fn assert_generated_key_conservation(
    coverage: &inventory_assessment::finance::attribution_coverage::AttributionCoverage<'_, '_, '_>,
) -> Result<(), TestCaseError> {
    for key in coverage.key_totals() {
        let evidence = key.evidence();
        prop_assert_eq!(
            evidence
                .matched_lines()
                .checked_add(evidence.unresolved_lines()),
            Some(evidence.observed_lines())
        );
        prop_assert_eq!(
            key.matched().checked_add(key.unresolved()),
            Ok(key.observed())
        );
    }
    let source_lines = coverage.evidence();
    prop_assert_eq!(
        source_lines
            .matched_lines()
            .checked_add(source_lines.unresolved_lines()),
        Some(source_lines.observed_lines())
    );
    Ok(())
}

#[test]
fn generated_signed_inputs_conserve_matched_and_unresolved_amounts() -> Result<(), Box<dyn Error>> {
    with_complete_graph(|catalog, graph, index| {
        let mut runner = TestRunner::new(ProptestConfig {
            cases: 16,
            rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B0_0007),
            ..ProptestConfig::default()
        });
        for (first, second, first_matched, second_matched) in [
            (-100, 100, true, false),
            (-99, 99, false, true),
            (i32::MIN, i32::MAX, true, true),
            (i32::MAX, i32::MIN, false, false),
        ] {
            assert_generated_case(
                catalog,
                graph,
                index,
                first,
                second,
                first_matched,
                second_matched,
            )
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        }
        let strategy = (
            -100_i32..=100_i32,
            -100_i32..=100_i32,
            any::<bool>(),
            any::<bool>(),
        );
        runner
            .run(
                &strategy,
                |(first, second, first_matched, second_matched)| {
                    assert_generated_case(
                        catalog,
                        graph,
                        index,
                        first,
                        second,
                        first_matched,
                        second_matched,
                    )
                },
            )
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        Ok(())
    })
}

fn scaled_amount(units: i32) -> String {
    let magnitude = units.unsigned_abs();
    let sign = if units < 0 { "-" } else { "" };
    format!("{sign}0.{magnitude:010}")
}

#[test]
fn input_row_permutations_preserve_published_coverage() -> Result<(), Box<dyn Error>> {
    with_complete_graph(verify_permutation_results)
}

fn verify_permutation_results(
    catalog: &RuntimeCatalog<'_>,
    graph: &CanonicalGraph<'_>,
    index: &inventory_assessment::maps::graph::NeighborhoodAssessmentIndex<'_, '_, '_>,
) -> Result<(), Box<dyn Error>> {
    let rows = [
        cur_row(9, Some(RESOURCE_ID), "100"),
        cur_row(2, Some(RESOURCE_ID), "-20"),
        cur_row(5, None, "3"),
    ];
    let expected = published_coverage_for_rows(&rows, catalog, graph, index)?;
    for rank in 0_u8..6 {
        let permuted = permutation_at_rank(rows, rank);
        assert_eq!(
            published_coverage_for_rows(&permuted, catalog, graph, index)?,
            expected
        );
    }
    let mut runner = TestRunner::new(ProptestConfig {
        cases: 24,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B0_0008),
        ..ProptestConfig::default()
    });
    runner
        .run(&(0_u8..6), |rank| {
            let permuted = permutation_at_rank(rows, rank);
            let published = published_coverage_for_rows(&permuted, catalog, graph, index)
                .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
            prop_assert_eq!(&published, &expected);
            Ok(())
        })
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    Ok(())
}

fn permutation_at_rank(
    [first, second, third]: [Cur2ExportRow<'static>; 3],
    rank: u8,
) -> [Cur2ExportRow<'static>; 3] {
    match rank {
        0 => [first, second, third],
        1 => [first, third, second],
        2 => [second, first, third],
        3 => [second, third, first],
        4 => [third, first, second],
        _ => [third, second, first],
    }
}

fn published_coverage_for_rows(
    rows: &[Cur2ExportRow<'static>],
    catalog: &RuntimeCatalog<'_>,
    graph: &CanonicalGraph<'_>,
    index: &inventory_assessment::maps::graph::NeighborhoodAssessmentIndex<'_, '_, '_>,
) -> Result<Value, Box<dyn Error>> {
    let file = BillFile::ingest("coverage-order-permutation", rows)?;
    let bill = reconcile_bill(std::slice::from_ref(&file))?;
    let attributed = attribute_reconciliation(&bill, catalog, graph, index)?;
    let coverage = assess_attribution_coverage(AttributionCoverageInput::Reconciled(&attributed))?;
    let expected = (
        AttributionCoverageState::Partial,
        2,
        1,
        800_000_000_000,
        30_000_000_000,
        830_000_000_000,
    );
    let mut builder = ViewBuilder::new();
    builder.publish_finance_attribution(&coverage)?;
    let encoded = encode_assessment_json(&builder.finish())?;
    let decoded = decode_assessment_json(&encoded)?;
    let report = decoded
        .finance_attribution()
        .ok_or("published coverage missing")?;
    assert_published_report(report, &coverage, expected)?;
    assert_extensions_round_trip(&decoded)?;
    Ok(report.clone())
}

#[test]
fn invalid_and_duplicated_rows_are_rejected_before_coverage() {
    let first = cur_row(31, Some(RESOURCE_ID), "1");
    let duplicate = cur_row(31, None, "-1");
    assert!(matches!(
        BillFile::ingest("coverage-duplicate", &[first, duplicate]),
        Err(BillError::DuplicateSourceRow {
            file_id: "coverage-duplicate",
            row_number: 31,
        }),
    ));
    let malformed = Cur2ExportRow {
        amount: None,
        ..cur_row(32, Some(RESOURCE_ID), "1")
    };
    assert!(matches!(
        adapt_cur2_row(&malformed),
        Err(Cur2AdapterError::InvalidRequiredField {
            row_number: 32,
            field: RequiredField::Amount,
            state: FieldState::Missing,
        }),
    ));
}

#[test]
fn empty_file_is_a_provenance_only_unknown_not_an_empty_bill() -> Result<(), Box<dyn Error>> {
    let empty = BillFile::ingest("coverage-empty", &[])?;
    assert!(matches!(
        reconcile_bill(std::slice::from_ref(&empty)),
        Err(BillError::UnauthenticatedEmptyFile { file_index: 0 })
    ));
    let coverage = assess_attribution_coverage(AttributionCoverageInput::ObservedEmpty(&empty))?;
    assert_eq!(coverage.state(), AttributionCoverageState::Unknown);
    assert_eq!(coverage.evidence().observed_lines(), 0);
    assert_eq!(coverage.evidence().matched_lines(), 0);
    assert_eq!(coverage.evidence().unresolved_lines(), 0);
    assert!(coverage.key_totals().is_empty());
    assert!(coverage.source_bill().is_none());
    assert!(coverage.source_evidence().is_none());
    assert!(coverage.source_status().is_none());
    assert!(coverage.graph_coverage().is_none());
    assert!(
        matches!(coverage.source(), AttributionCoverageSource::ObservedEmpty(file)
        if std::ptr::eq(file, &empty))
    );
    assert_eq!(coverage.observed_empty_file_id(), Some("coverage-empty"));
    assert_eq!(
        coverage.observed_empty_checksum(),
        Some(empty.content_checksum())
    );
    assert_published_coverage(
        &coverage,
        (AttributionCoverageState::Unknown, 0, 0, 0, 0, 0),
    )?;
    let nonempty_row = cur_row(1, None, "0");
    let nonempty = BillFile::ingest("coverage-nonempty", &[nonempty_row])?;
    assert_eq!(
        assess_attribution_coverage(AttributionCoverageInput::ObservedEmpty(&nonempty)),
        Err(AttributionCoverageError::ObservedEmptyHasLines),
    );
    Ok(())
}

#[test]
fn attribution_currency_totals_accept_representable_signed_cancellation()
-> Result<(), Box<dyn Error>> {
    let max = "17014118346046923173168730371.5884105727";
    let negative_max = "-17014118346046923173168730371.5884105727";
    let one = "0.0000000001";
    for graph_coverage in [SnapshotCoverage::Complete, SnapshotCoverage::Partial] {
        with_graph_coverage(graph_coverage, |catalog, graph, index| {
            let expected_state = if graph_coverage == SnapshotCoverage::Complete {
                AttributionCoverageState::Complete
            } else {
                AttributionCoverageState::Partial
            };
            for [a, b, c] in [
                [max, one, negative_max],
                [max, negative_max, one],
                [one, max, negative_max],
                [one, negative_max, max],
                [negative_max, max, one],
                [negative_max, one, max],
            ] {
                let mut second = cur_row(2, Some(RESOURCE_ID), b);
                second.usage = Some("BoxUsage:m7i.xlarge");
                let mut third = cur_row(3, Some(RESOURCE_ID), c);
                third.usage = Some("BoxUsage:m7i.2xlarge");
                let rows = [cur_row(1, Some(RESOURCE_ID), a), second, third];
                let file = BillFile::ingest("coverage-signed-cancellation", &rows)?;
                let bill = reconcile_bill(std::slice::from_ref(&file))?;
                let report = attribute_reconciliation(&bill, catalog, graph, index)?;
                let coverage =
                    assess_attribution_coverage(AttributionCoverageInput::Reconciled(&report))?;
                assert_eq!(coverage.key_totals().len(), 3);
                assert_eq!(coverage.evidence().matched_lines(), 3);
                assert_eq!(coverage.evidence().unresolved_lines(), 0);
                assert_eq!(coverage.state(), expected_state);
                let totals = coverage.totals()?;
                assert_eq!(totals.len(), 1);
                let total = totals.first().ok_or("missing USD total")?;
                assert_eq!(total.currency(), Currency::USD);
                assert_eq!(total.state(), expected_state);
                assert_eq!(total.evidence().observed_lines(), 3);
                assert_eq!(total.observed(), Money::new(1, Currency::USD));
                assert_eq!(total.matched(), Money::new(1, Currency::USD));
                assert_eq!(total.unresolved(), Money::new(0, Currency::USD));

                let mut builder = ViewBuilder::new();
                builder.publish_finance_attribution(&coverage)?;
                let decoded = decode_assessment_json(&encode_assessment_json(&builder.finish())?)?;
                let published = decoded
                    .finance_attribution()
                    .ok_or("signed finance attribution missing")?;
                assert_published_totals(published, &coverage)?;
            }
            let mut second = cur_row(2, Some(RESOURCE_ID), one);
            second.usage = Some("BoxUsage:m7i.xlarge");
            let rows = [cur_row(1, Some(RESOURCE_ID), max), second];
            let file = BillFile::ingest("coverage-real-overflow", &rows)?;
            let bill = reconcile_bill(std::slice::from_ref(&file))?;
            let report = attribute_reconciliation(&bill, catalog, graph, index)?;
            let coverage =
                assess_attribution_coverage(AttributionCoverageInput::Reconciled(&report))?;
            assert_eq!(coverage.key_totals().len(), 2);
            assert!(matches!(
                coverage.totals(),
                Err(AttributionCoverageError::Amount(
                    inventory_assessment::prices::p01::PriceError::Overflow
                ))
            ));
            Ok(())
        })?;
    }
    Ok(())
}
