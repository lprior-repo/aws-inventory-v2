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

use inventory_assessment::evidence::edge::{NativeAuthorityEvidence, ScopeEvidence};
use inventory_assessment::finance::bill::{BillExport, reconcile_bill_exports};
use inventory_assessment::finance::cur_attribution::{
    Attribution, AttributionError, AttributionReport, InventoryFreshness, UnresolvedReason,
    attribute_reconciliation, attribute_reconciliation_with_inventory,
};
use inventory_assessment::finance::cur_line::{CurField, CurParseError};
use inventory_assessment::finance::cur2_adapter::{Cur2AdapterError, Cur2ExportRow};
use inventory_assessment::finance::gpu_sagemaker_spend::{
    ComputeSpendAttribution, aggregate_attributed_gpu_sagemaker,
};
use inventory_assessment::finance::resource_identity::UnmatchedReason;
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope, ResolutionStatus,
};
use inventory_assessment::snapshot::s18::CompleteInventory;
use inventory_assessment::snapshot::snap;
use inventory_core::catalog::runtime::{RelationTargetMode, RuntimeCatalog};
use inventory_core::inventory::EpochMillis;
use inventory_core::inventory::{EdgeSource, Observation, ResourceKey, ScopeOutcome};
use inventory_core::record::{Exclusions, FieldId, KeyRef, RecordBuilder, ValueRef};
use inventory_fleet_core::Partition;
use std::error::Error;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KIND: &str = "AWS::EC2::Instance";
const ID: &str = "i-0123ABcd";
const EVIDENCE_KEY: &[&str] = &["assessment-aib05-reference"];

#[path = "test_support/aib05_absence.rs"]
mod aib05_absence;
#[macro_use]
#[path = "support/checks.rs"]
mod checks;
mod aib05_fixture;
#[path = "ais18_fixture.rs"]
mod inventory_committed_fixture;

fn catalog() -> Result<RuntimeCatalog<'static>, Box<dyn Error>> {
    Ok(RuntimeCatalog::from_bytes(include_bytes!(
        "../../../catalog/aws-api.catalog"
    ))?)
}

fn endpoint(id: &str) -> Result<Endpoint<'_>, inventory_assessment::snapshot::s05::CodecError> {
    Endpoint::new(ACCOUNT, REGION, KIND, id)
}

fn row<'a>(number: usize, id: &'a str, line_type: &'a str, amount: &'a str) -> Cur2ExportRow<'a> {
    row_with(number, Some(id), ACCOUNT, REGION, "USD", line_type, amount)
}

fn row_with<'a>(
    number: usize,
    id: Option<&'a str>,
    account: &'a str,
    region: &'a str,
    currency: &'a str,
    line_type: &'a str,
    amount: &'a str,
) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        row_number: number,
        line_item_type: Some(line_type),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("210987654321"),
        usage_account: Some(account),
        region: Some(region),
        service: Some("AmazonEC2"),
        usage: Some("BoxUsage:t3.micro"),
        usage_start: Some("2026-01-05T12:00:00Z"),
        usage_end: Some("2026-01-05T13:00:00Z"),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some(currency),
        resource_id: id,
        bedrock_model: None,
    }
}

fn ambiguity_observations(
    source: &ResourceKey,
    candidate_a: &ResourceKey,
    candidate_b: &ResourceKey,
) -> Result<[Observation; 3], Box<dyn Error>> {
    Ok([
        Observation::new(
            candidate_a.clone(),
            observation_record("target-value")?,
            &Exclusions::none(),
            None,
        )?,
        Observation::new(
            candidate_b.clone(),
            observation_record("target-value")?,
            &Exclusions::none(),
            None,
        )?,
        Observation::new(
            source.clone(),
            observation_record("source-not-target")?,
            &Exclusions::none(),
            None,
        )?,
    ])
}

fn ambiguous_reference<'a>(
    source: Endpoint<'a>,
    candidates: &[Endpoint<'a>; 2],
    census: &EndpointEvidenceSet<'a>,
) -> Result<ReferenceOutcome<'a>, Box<dyn Error>> {
    Ok(ReferenceOutcome::ambiguous_with_evidence(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        Reference::new(
            &ReferenceScope::new(ACCOUNT, REGION, KIND),
            RelationTargetMode::SelectedFields,
            &[101],
            "target-value",
            &[KIND],
        )?,
        candidates,
        &(census, EVIDENCE_KEY),
    )?)
}

fn assert_missing_evidence_conserves_sources(
    report: &AttributionReport<'_, '_, '_>,
    bill: &inventory_assessment::finance::bill::BillReconciliation<'_, '_>,
) -> Result<(), Box<dyn Error>> {
    check_eq!(report.line_count(), bill.contributions().len());
    check_eq!(report.contributions().len(), bill.contributions().len());
    let mut usd = 0_i128;
    let mut eur = 0_i128;
    for (attributed, source) in report.contributions().iter().zip(bill.contributions()) {
        check_eq!(attributed.contribution(), source);
        check_eq!(attributed.amount(), source.amount());
        check_eq!(attributed.source_file_index(), source.source_file_index());
        check_eq!(attributed.source_line_index(), source.source_line_index());
        check_eq!(
            attributed.source_row_number(),
            source.source_line().row_number()
        );
        match attributed.key().currency() {
            Currency::USD => {
                usd = usd
                    .checked_add(attributed.amount().scaled_units())
                    .ok_or("USD source amount total overflow")?;
            }
            Currency::EUR => {
                eur = eur
                    .checked_add(attributed.amount().scaled_units())
                    .ok_or("EUR source amount total overflow")?;
            }
            currency => return Err(format!("unexpected currency {currency:?}").into()),
        }
    }
    check_eq!(usd, 16_000_000_000);
    check_eq!(eur, 5_000_000_000);
    check_eq!(report.source_bill().line_count(), bill.line_count());
    Ok(())
}

fn assert_ambiguous_spend(report: &AttributionReport<'_, '_, '_>) -> Result<(), Box<dyn Error>> {
    check_eq!(report.line_count(), 1);
    check_eq!(report.matched_count(), 0);
    check_eq!(report.unresolved_count(), 1);
    check_eq!(report.totals().len(), 1);
    let total = report.totals().first().ok_or("missing source total")?;
    let contribution = report
        .contributions()
        .first()
        .ok_or("missing contribution")?;
    check_eq!(total.net().scaled_units(), 20_000_000_000);
    check_eq!(contribution.amount().scaled_units(), 20_000_000_000);
    check_eq!(
        contribution.attribution(),
        &Attribution::Unresolved(UnresolvedReason::AmbiguousRelationship),
    );
    Ok(())
}

#[test]
fn inventory_attribution_rejects_index_from_a_distinct_same_node_graph()
-> Result<(), Box<dyn Error>> {
    let catalog = catalog()?;
    let observed = endpoint("i-inventory")?;
    let key = observed.resource_key()?;
    let observation = Observation::new(
        key.clone(),
        observation_record("i-inventory")?,
        &Exclusions::none(),
        None,
    )?;
    let entries = [EndpointEvidence::new(&observation, &[])];
    let expected = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot_bytes = aib05_fixture::committed_snapshot(&entries, expected.catalog_digest)?;
    let snapshot = snap::open(&expected, &snapshot_bytes)?;
    let inventory = CompleteInventory::open(&expected, &catalog, &snapshot_bytes, &entries)?;
    let nodes = [key];
    let bill_rows = [row(31, ID, "Usage", "1.0000000000")];
    let exports = [BillExport::new("graph-binding-source", &bill_rows)];
    let bill = reconcile_bill_exports(&exports)?;
    let supplied_references: [ReferenceOutcome<'_>; 0] = [];
    let source = observed;
    let target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedFields,
        &[101],
        "i-inventory",
        &[KIND],
    )?;
    let indexed_references = [ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target,
        source,
        EVIDENCE_KEY,
    )?];
    let supplied_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &supplied_references,
        evidence: &[],
    })?;
    let indexed_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &indexed_references,
        evidence: &[],
    })?;
    let index = indexed_graph.neighborhood_index(&[])?;
    let freshness = InventoryFreshness::new(EpochMillis::new(1)?, 60_000);
    assert_inventory_graph_binding(
        &bill,
        &catalog,
        (&indexed_graph, &supplied_graph, &index),
        &snapshot,
        &inventory,
        freshness,
    )?;
    Ok(())
}

fn assert_inventory_graph_binding(
    bill: &inventory_assessment::finance::bill::BillReconciliation<'_, '_>,
    catalog: &RuntimeCatalog<'_>,
    graphs: (
        &CanonicalGraph<'_>,
        &CanonicalGraph<'_>,
        &inventory_assessment::maps::graph::NeighborhoodAssessmentIndex<'_, '_, '_>,
    ),
    snapshot: &inventory_assessment::snapshot::snap::Snapshot<'_>,
    inventory: &CompleteInventory<'_>,
    freshness: InventoryFreshness,
) -> Result<(), Box<dyn Error>> {
    let (indexed_graph, supplied_graph, index) = graphs;
    check!(index.is_bound_to_graph(indexed_graph));
    check!(!index.is_bound_to_graph(supplied_graph));
    let report = attribute_reconciliation_with_inventory(
        bill,
        catalog,
        indexed_graph,
        index,
        snapshot,
        inventory,
        freshness,
    )?;
    check_eq!(report.inventory_generation(), Some(snapshot.generation()));
    check_eq!(report.line_count(), bill.line_count());
    let contribution = report
        .contributions()
        .first()
        .ok_or("missing contribution")?;
    let source = bill
        .contributions()
        .first()
        .ok_or("missing bill contribution")?;
    check_eq!(contribution.contribution(), source);
    check!(!matches!(
        contribution.attribution(),
        Attribution::Matched(_)
    ));
    check!(matches!(
        attribute_reconciliation_with_inventory(
            bill,
            catalog,
            supplied_graph,
            index,
            snapshot,
            inventory,
            freshness,
        ),
        Err(AttributionError::GraphIndexMismatch),
    ));
    Ok(())
}

#[test]
fn regional_census_preserves_unmatched_signed_spend_without_exact_catalog_authority()
-> Result<(), Box<dyn Error>> {
    let catalog = catalog()?;
    let observed = endpoint("i-inventory")?;
    let key = observed.resource_key()?;
    let observation = Observation::new(
        key.clone(),
        observation_record("i-inventory")?,
        &Exclusions::none(),
        None,
    )?;
    let entries = [EndpointEvidence::new(&observation, &[])];
    let expected = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot_bytes = aib05_fixture::committed_snapshot(&entries, expected.catalog_digest)?;
    let snapshot = snap::open(&expected, &snapshot_bytes)?;
    let inventory = CompleteInventory::open(&expected, &catalog, &snapshot_bytes, &entries)?;
    let nodes = [key];
    let references: [ReferenceOutcome<'_>; 0] = [];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &references,
        evidence: &[],
    })?;
    let index = graph.neighborhood_index(&[])?;
    let mut unmatched = row(41, "i-absent", "Credit", "-0.2300000000");
    unmatched.bill_billing_period_start_date = Some("1970-01-01T00:00:00Z");
    unmatched.usage_start = Some("1970-01-01T00:00:00Z");
    unmatched.usage_end = Some("1970-01-01T00:00:00.001Z");
    let unmatched_rows = [unmatched];
    let exports = [BillExport::new(
        "regional-incomplete-census-source",
        &unmatched_rows,
    )];
    let bill = reconcile_bill_exports(&exports)?;
    let volume = Endpoint::new(ACCOUNT, REGION, "AWS::EC2::Volume", "vol-0123456789abcdef0")?
        .resource_key()?;
    check!(!inventory.has_complete_enumeration(&volume.account, &volume.region, &volume.kind));
    check!(
        inventory.membership(&volume)
            == inventory_assessment::snapshot::s18::InventoryMembership::Unobserved
    );
    let report = attribute_reconciliation_with_inventory(
        &bill,
        &catalog,
        &graph,
        &index,
        &snapshot,
        &inventory,
        InventoryFreshness::new(EpochMillis::new(1)?, 0),
    )?;
    check_eq!(report.matched_count(), 0);
    check_eq!(report.unresolved_count(), 1);
    check_eq!(report.contributions().len(), 1);
    let contribution = report
        .contributions()
        .first()
        .ok_or("missing contribution")?;
    let total = report.totals().first().ok_or("missing source total")?;
    check_eq!(contribution.source_row_number(), 41);
    check_eq!(contribution.amount().scaled_units(), -2_300_000_000);
    check_eq!(
        contribution.attribution(),
        &Attribution::Unresolved(UnresolvedReason::IncompleteNeighborhood)
    );
    check_eq!(total.net().scaled_units(), -2_300_000_000);
    check_eq!(report.inventory_generation(), Some(snapshot.generation()));
    check!(!report.is_complete_attribution());
    Ok(())
}

#[test]
fn verified_ambiguous_relationship_never_arbitrarily_attributes() -> Result<(), Box<dyn Error>> {
    let source = endpoint("i-source")?;
    let candidate_a = endpoint("i-candidate-a")?;
    let candidate_b = endpoint("i-candidate-b")?;
    let source_key = source.resource_key()?;
    let candidate_key_a = candidate_a.resource_key()?;
    let candidate_key_b = candidate_b.resource_key()?;
    let observations = ambiguity_observations(&source_key, &candidate_key_a, &candidate_key_b)?;
    let mut entries = observations
        .each_ref()
        .map(|observation| EndpointEvidence::new(observation, &[]));
    entries.sort_by_key(EndpointEvidence::endpoint);
    let authority = aib05_fixture::authority(3, 1)?;
    authority.validate()?;
    let (directory, file) = aib05_fixture::census_image(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let candidates = [candidate_a, candidate_b];
    let ambiguous = ambiguous_reference(source, &candidates, &census)?;
    check_eq!(ambiguous.resolution(), ResolutionStatus::VerifiedAmbiguous);
    let candidate_target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::CanonicalId,
        &[],
        "i-source",
        &[KIND],
    )?;
    let candidate_reference = ReferenceOutcome::resolved_with_evidence(
        candidate_a,
        &ReferenceRelation::new("parent", EdgeSource::ReviewedRule),
        candidate_target,
        source,
        &(&census, EVIDENCE_KEY),
    )?;
    check_eq!(
        candidate_reference.resolution(),
        ResolutionStatus::VerifiedResolved
    );
    let references = [ambiguous, candidate_reference];
    let nodes = [source_key, candidate_key_a, candidate_key_b];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &references,
        evidence: &[],
    })?;
    let outcomes = [ScopeOutcome::Complete];
    let scope_reference = references.get(1).ok_or("missing candidate reference")?;
    let candidate_scope = ScopeEvidence::new(candidate_a, 1, &outcomes, scope_reference)?
        .with_native_authority(&native, 0)?;
    let scopes = [candidate_scope];
    let index = graph.neighborhood_index(&scopes)?;
    let rows = [row(21, "i-candidate-a", "Usage", "2.0000000000")];
    let exports = [BillExport::new("ambiguous-source", &rows)];
    let bill = reconcile_bill_exports(&exports)?;
    let catalog = catalog()?;
    let report = attribute_reconciliation(&bill, &catalog, &graph, &index)?;
    assert_ambiguous_spend(&report)?;
    let missing_index = graph.neighborhood_index(&[])?;
    let missing_scope = attribute_reconciliation(&bill, &catalog, &graph, &missing_index)?;
    assert_ambiguous_spend(&missing_scope)
}

#[test]
fn cur2_parser_rejects_control_bearing_resource_id_before_attribution() -> Result<(), Box<dyn Error>>
{
    let row = row(20, "visible\u{0085}control", "Usage", "1.0000000000");
    check_eq!(
        inventory_assessment::finance::cur2_adapter::adapt_cur2_row(&row),
        Err(Cur2AdapterError::Normalization {
            row_number: 20,
            source: CurParseError::InvalidIdentity(CurField::ResourceId),
        }),
    );
    Ok(())
}

#[test]
fn missing_usage_account_stays_unresolved_and_recovery_attributes_next_call()
-> Result<(), Box<dyn Error>> {
    let missing_account = Cur2ExportRow {
        usage_account: None,
        ..row(51, ID, "Usage", "2.0000000000")
    };
    let missing_account_rows = [missing_account];
    let exports = [BillExport::new(
        "missing-usage-account",
        &missing_account_rows,
    )];
    let bill = reconcile_bill_exports(&exports)?;
    let catalog = catalog()?;
    with_complete_scoped_graph(|graph, index, nodes| {
        let unresolved = attribute_reconciliation(&bill, &catalog, graph, index)?;
        check_eq!(unresolved.line_count(), 1);
        check_eq!(unresolved.matched_count(), 0);
        check_eq!(unresolved.unresolved_count(), 1);
        let Some(total) = unresolved.totals().first() else {
            return Err("missing source total".into());
        };
        let Some(contribution) = unresolved.contributions().first() else {
            return Err("missing unresolved contribution".into());
        };
        check_eq!(total.net().scaled_units(), 20_000_000_000);
        check_eq!(contribution.amount().scaled_units(), 20_000_000_000);
        check_eq!(
            contribution.attribution(),
            &Attribution::Unresolved(UnresolvedReason::Identity(
                inventory_assessment::finance::resource_identity::UnmatchedReason::MissingAccount,
            )),
        );

        let recovery_rows = [row(52, ID, "Usage", "1.0000000000")];
        let recovery_exports = [BillExport::new("usage-account-recovery", &recovery_rows)];
        let recovery_bill = reconcile_bill_exports(&recovery_exports)?;
        let recovered = attribute_reconciliation(&recovery_bill, &catalog, graph, index)?;
        check_eq!(recovered.line_count(), 1);
        check_eq!(recovered.matched_count(), 1);
        check_eq!(recovered.unresolved_count(), 0);
        let Some(present_contribution) = recovered.contributions().first() else {
            return Err("missing recovered contribution".into());
        };
        let Some(expected_resource) = nodes.first() else {
            return Err("missing graph resource".into());
        };
        check_eq!(present_contribution.source_row_number(), 52);
        check_eq!(present_contribution.amount().scaled_units(), 10_000_000_000);
        check!(matches!(
            present_contribution.attribution(),
            Attribution::Matched(resource) if *resource == expected_resource
        ));
        Ok(())
    })
}

#[test]
fn public_attribution_conserves_scoped_signed_spend_and_recovers_between_calls()
-> Result<(), Box<dyn Error>> {
    let first_rows = full_flow_first_rows();
    let second_rows = [
        row(17, ID, "Usage", "0.5000000000"),
        row_with(
            18,
            Some(ID),
            ACCOUNT,
            REGION,
            "EUR",
            "Usage",
            "0.5000000000",
        ),
    ];
    let exports = [
        BillExport::new("attribution-source-a", &first_rows),
        BillExport::new("attribution-source-b", &second_rows),
    ];
    let bill = reconcile_bill_exports(&exports)?;
    let catalog = catalog()?;
    with_complete_scoped_graph(|graph, index, nodes| {
        let report = attribute_reconciliation(&bill, &catalog, graph, index)?;
        assert_complete_report(&report, &bill, nodes)?;
        assert_foreign_index_rejected(&bill, &catalog, graph, index, nodes)?;
        assert_missing_scope_keeps_lines(&bill, &catalog, graph)?;
        assert_recovery_after_adverse_line(&catalog, graph, index, nodes)
    })
}

fn full_flow_first_rows() -> [Cur2ExportRow<'static>; 6] {
    [
        row(11, ID, "Usage", "1.2300000000"),
        row(12, "i-missing", "Credit", "-0.2300000000"),
        row_with(13, None, ACCOUNT, REGION, "USD", "Usage", "0.0100000000"),
        row_with(
            14,
            Some(""),
            ACCOUNT,
            REGION,
            "USD",
            "Usage",
            "0.0200000000",
        ),
        row_with(
            15,
            Some("arn:aws:ec2:us-east-1:123456789012:instance/"),
            ACCOUNT,
            REGION,
            "USD",
            "Usage",
            "0.0300000000",
        ),
        row_with(
            16,
            Some(ID),
            "999999999999",
            REGION,
            "USD",
            "Usage",
            "0.0400000000",
        ),
    ]
}

fn with_complete_scoped_graph<T>(
    action: impl for<'graph, 'data, 'scope> FnOnce(
        &'graph CanonicalGraph<'data>,
        &inventory_assessment::maps::graph::NeighborhoodAssessmentIndex<'graph, 'data, 'scope>,
        &'data [ResourceKey],
    ) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let target = endpoint(ID)?;
    let key = target.resource_key()?;
    let observation = Observation::new(
        key.clone(),
        observation_record(ID)?,
        &Exclusions::none(),
        None,
    )?;
    let entries = [EndpointEvidence::new(&observation, &[])];
    let authority = aib05_fixture::authority(1, 1)?;
    authority.validate()?;
    let (directory, file) = aib05_fixture::census_image(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let references = [resolved_reference(target, &census)?];
    let nodes = [key];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &references,
        evidence: &[],
    })?;
    let outcomes = [ScopeOutcome::Complete];
    let scope_reference = references.first().ok_or("missing resolved reference")?;
    let scope = ScopeEvidence::new(target, 1, &outcomes, scope_reference)?
        .with_native_authority(&native, 0)?;
    let scopes = [scope];
    let index = graph.neighborhood_index(&scopes)?;
    action(&graph, &index, &nodes)
}

fn resolved_reference<'a>(
    target: Endpoint<'a>,
    census: &EndpointEvidenceSet<'a>,
) -> Result<ReferenceOutcome<'a>, Box<dyn Error>> {
    Ok(ReferenceOutcome::resolved_with_evidence(
        target,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        Reference::new(
            &ReferenceScope::new(ACCOUNT, REGION, KIND),
            RelationTargetMode::SelectedFields,
            &[101],
            ID,
            &[KIND],
        )?,
        target,
        &(census, EVIDENCE_KEY),
    )?)
}

fn assert_complete_report(
    report: &AttributionReport<'_, '_, '_>,
    bill: &inventory_assessment::finance::bill::BillReconciliation<'_, '_>,
    nodes: &[ResourceKey],
) -> Result<(), Box<dyn Error>> {
    check_eq!(report.line_count(), 8);
    check_eq!(report.matched_count(), 3);
    check_eq!(report.unresolved_count(), 5);
    check_eq!(report.source_bill().file_count(), 2);
    check_eq!(report.source_bill().line_count(), 8);
    check_eq!(
        report
            .source_evidence()
            .iter()
            .map(|evidence| evidence.source_row_count())
            .sum::<usize>(),
        8
    );
    check_eq!(report.totals().len(), 6);
    check_eq!(currency_total(report, Currency::USD)?, 16_000_000_000);
    check_eq!(currency_total(report, Currency::EUR)?, 5_000_000_000);
    assert_line_results_conserve_currency(report, bill, nodes)?;
    check!(report.is_provisional());
    check!(!report.is_complete_attribution());
    Ok(())
}

fn currency_total(
    report: &AttributionReport<'_, '_, '_>,
    currency: Currency,
) -> Result<i128, Box<dyn Error>> {
    let mut found = false;
    let mut total = 0_i128;
    for entry in report
        .totals()
        .iter()
        .filter(|entry| entry.key().currency() == currency)
    {
        found = true;
        total = total
            .checked_add(entry.net().scaled_units())
            .ok_or("currency source total overflow")?;
    }
    if found {
        Ok(total)
    } else {
        Err(format!("{currency:?} source total missing").into())
    }
}

fn assert_line_results_conserve_currency(
    report: &AttributionReport<'_, '_, '_>,
    bill: &inventory_assessment::finance::bill::BillReconciliation<'_, '_>,
    nodes: &[ResourceKey],
) -> Result<(), Box<dyn Error>> {
    let (mut usd, mut eur) = (0_i128, 0_i128);
    for (attributed, source) in report.contributions().iter().zip(bill.contributions()) {
        check_eq!(attributed.contribution(), source);
        check_eq!(attributed.amount(), source.amount());
        check_eq!(attributed.key(), source.key());
        check_eq!(attributed.source_file_index(), source.source_file_index());
        check_eq!(attributed.source_line_index(), source.source_line_index());
        assert_source_row_result(attributed, nodes)?;
        let total = match attributed.key().currency() {
            Currency::USD => &mut usd,
            Currency::EUR => &mut eur,
            currency => return Err(format!("unexpected currency {currency:?}").into()),
        };
        *total = total
            .checked_add(attributed.amount().scaled_units())
            .ok_or("attributed source amount overflow")?;
    }
    check_eq!(usd, currency_total(report, Currency::USD)?);
    check_eq!(eur, currency_total(report, Currency::EUR)?);
    Ok(())
}

fn assert_source_row_result(
    line: &inventory_assessment::finance::cur_attribution::AttributedContribution<'_, '_, '_>,
    nodes: &[ResourceKey],
) -> Result<(), Box<dyn Error>> {
    let expected_resource = nodes.first().ok_or("missing graph resource")?;
    let unresolved = |reason| Attribution::Unresolved(reason);
    match line.source_row_number() {
        11 | 17 | 18 => check!(matches!(
            line.attribution(),
            Attribution::Matched(resource) if *resource == expected_resource
        )),
        12 | 16 => check_eq!(
            line.attribution(),
            &unresolved(UnresolvedReason::IncompleteNeighborhood)
        ),
        13 | 14 => check_eq!(
            line.attribution(),
            &unresolved(UnresolvedReason::Identity(
                UnmatchedReason::MissingResourceId
            ))
        ),
        15 => check_eq!(
            line.attribution(),
            &unresolved(UnresolvedReason::Identity(UnmatchedReason::UnknownService))
        ),
        number => return Err(format!("unexpected source row {number}").into()),
    }
    Ok(())
}

fn assert_foreign_index_rejected(
    bill: &inventory_assessment::finance::bill::BillReconciliation<'_, '_>,
    catalog: &RuntimeCatalog<'_>,
    graph: &CanonicalGraph<'_>,
    index: &inventory_assessment::maps::graph::NeighborhoodAssessmentIndex<'_, '_, '_>,
    nodes: &[ResourceKey],
) -> Result<(), Box<dyn Error>> {
    let foreign = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes,
        edges: &[],
        evidence: &[],
    })?;
    check!(matches!(
        attribute_reconciliation(bill, catalog, &foreign, index),
        Err(AttributionError::GraphIndexMismatch),
    ));
    check!(index.is_bound_to_graph(graph));
    Ok(())
}

fn assert_missing_scope_keeps_lines(
    bill: &inventory_assessment::finance::bill::BillReconciliation<'_, '_>,
    catalog: &RuntimeCatalog<'_>,
    graph: &CanonicalGraph<'_>,
) -> Result<(), Box<dyn Error>> {
    let index = graph.neighborhood_index(&[])?;
    let report = attribute_reconciliation(bill, catalog, graph, &index)?;
    check_eq!(report.matched_count(), 0);
    assert_missing_evidence_conserves_sources(&report, bill)?;
    check!(
        report
            .contributions()
            .iter()
            .all(|line| { !matches!(line.attribution(), Attribution::Matched(_)) })
    );
    check!(report.contributions().iter().all(|line| {
        line.source_row_number() != 11
            || line.attribution()
                == &Attribution::Unresolved(UnresolvedReason::IncompleteScopeEvidence)
    }));
    Ok(())
}

fn assert_recovery_after_adverse_line(
    catalog: &RuntimeCatalog<'_>,
    graph: &CanonicalGraph<'_>,
    index: &inventory_assessment::maps::graph::NeighborhoodAssessmentIndex<'_, '_, '_>,
    nodes: &[ResourceKey],
) -> Result<(), Box<dyn Error>> {
    let expected_resource = nodes.first().ok_or("missing graph resource")?;
    let rows = [row(101, ID, "Usage", "1.0000000000")];
    let exports = [BillExport::new("recovery-source", &rows)];
    let bill = reconcile_bill_exports(&exports)?;
    let report = attribute_reconciliation(&bill, catalog, graph, index)?;
    check_eq!(report.line_count(), 1);
    check_eq!(report.matched_count(), 1);
    check_eq!(report.unresolved_count(), 0);
    let contribution = report
        .contributions()
        .first()
        .ok_or("missing contribution")?;
    check_eq!(contribution.source_row_number(), 101);
    check!(matches!(
        contribution.attribution(),
        Attribution::Matched(resource) if *resource == expected_resource
    ));
    Ok(())
}

fn observation_record(id: &str) -> Result<inventory_core::record::Record, Box<dyn Error>> {
    let mut record = RecordBuilder::new(4096, 32, 10)?;
    record.begin_map(None)?;
    record.scalar(Some(KeyRef::Field(FieldId::new(101)?)), ValueRef::Text(id))?;
    record.end()?;
    Ok(record.finish()?)
}
