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
use inventory_assessment::evidence::view::ViewBuilder;
use inventory_assessment::finance::attribution_coverage::{
    AttributionCoverageInput, AttributionCoverageState, assess_attribution_coverage,
};
use inventory_assessment::finance::bill::{
    BillCalculationStatus, BillEvidenceQualification, BillFile, reconcile_bill,
};
use inventory_assessment::finance::cur_attribution::attribute_reconciliation;
use inventory_assessment::finance::cur2_adapter::Cur2ExportRow;
use inventory_assessment::maps::financial::{
    AmountError, FinancialAvailability, FinancialProjectionError, FinancialPublication,
    ProjectionInput, project_financial,
};
use inventory_assessment::maps::graph::{
    CanonicalGraph, NeighborhoodAssessmentIndex, SnapshotCoverage, SnapshotEvidence,
};
use inventory_assessment::maps::html::{
    RenderError as HtmlRenderError, RenderLimits as HtmlRenderLimits, render_html,
};
use inventory_assessment::maps::layout::LayoutError;
use inventory_assessment::maps::mermaid::{RenderLimits, render_mermaid};
use inventory_assessment::maps::ownership::{OwnershipEvidence, OwnershipStatus, OwnershipView};
use inventory_assessment::maps::scene::prepare_published_financial_scene;
use inventory_assessment::prices::p01::{Currency, Money};
use inventory_assessment::report::json::{
    decode as decode_assessment_json, encode as encode_assessment_json,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope, Resolution, ResolutionStatus,
};
use inventory_core::catalog::runtime::{RelationTargetMode, RuntimeCatalog};
use inventory_core::inventory::{
    AccountId, EdgeSource, Observation, ResourceId, ResourceKey, ScopeOutcome,
};
use inventory_core::record::{Exclusions, FieldId, KeyRef, RecordBuilder, ValueRef};
use std::error::Error;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KIND: &str = "AWS::EC2::Instance";
const ID: &str = "i-0123ABcd";
const EVIDENCE_KEY: &[&str] = &["assessment-aiv10-reference"];

mod aib05_fixture;
#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "aiv22/oracle.rs"]
mod mermaid_oracle;

fn catalog() -> Result<RuntimeCatalog<'static>, Box<dyn Error>> {
    Ok(RuntimeCatalog::from_bytes(include_bytes!(
        "../../../catalog/aws-api.catalog"
    ))?)
}

fn key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(aiv_common::key_with(ACCOUNT, REGION, KIND, ID)?)
}

fn endpoint() -> Result<Endpoint<'static>, Box<dyn Error>> {
    Ok(aiv_common::endpoint_with(ACCOUNT, REGION, KIND, ID)?)
}

fn row<'a>(number: usize, resource_id: Option<&'a str>, amount: &'a str) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        row_number: number,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("210987654321"),
        usage_account: Some(ACCOUNT),
        region: Some(REGION),
        service: Some("AmazonEC2"),
        usage: Some("BoxUsage:t3.micro"),
        usage_start: Some("2026-01-05T12:00:00Z"),
        usage_end: Some("2026-01-05T13:00:00Z"),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id,
        bedrock_model: None,
    }
}

fn observation_record() -> Result<inventory_core::record::Record, Box<dyn Error>> {
    let mut record = RecordBuilder::new(4096, 32, 10)?;
    record.begin_map(None)?;
    record.scalar(Some(KeyRef::Field(FieldId::new(101)?)), ValueRef::Text(ID))?;
    record.end()?;
    Ok(record.finish()?)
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

fn with_complete_graph<T>(
    action: impl for<'graph, 'data, 'scope> FnOnce(
        &'graph CanonicalGraph<'data>,
        &NeighborhoodAssessmentIndex<'graph, 'data, 'scope>,
        &'data [ResourceKey],
        &'data [ReferenceOutcome<'data>],
    ) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    with_graph_coverage(SnapshotCoverage::Complete, action)
}

fn with_graph_coverage<T>(
    coverage: SnapshotCoverage,
    action: impl for<'graph, 'data, 'scope> FnOnce(
        &'graph CanonicalGraph<'data>,
        &NeighborhoodAssessmentIndex<'graph, 'data, 'scope>,
        &'data [ResourceKey],
        &'data [ReferenceOutcome<'data>],
    ) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let target = endpoint()?;
    let key = key()?;
    let observation = Observation::new(
        key.clone(),
        observation_record()?,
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
        coverage,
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
    action(&graph, &index, &nodes, &references)
}

#[test]
fn attributed_and_unattributed_cur_spend_survive_the_public_consumer() -> Result<(), Box<dyn Error>>
{
    with_complete_graph(|graph, index, nodes, _edges| {
        let catalog = catalog()?;
        let ownership = OwnershipView::from_graph(graph, &[])?;
        let mut euro = row(3, None, "0.2500000000");
        euro.currency = Some("EUR");
        let rows = [
            row(1, Some(ID), "1.2500000000"),
            row(2, None, "0.7500000000"),
            euro,
        ];

        let view = project_financial(&ProjectionInput {
            source_id: "financial-accepted",
            rows: &rows,
            catalog: &catalog,
            graph,
            index,
            ownership: &ownership,
        })?;
        assert_eq!(view.availability(), FinancialAvailability::Available);
        assert_eq!(view.line_count(), 3);
        assert_eq!(view.matched_count(), 1);
        assert_eq!(view.unresolved_count(), 2);
        assert_eq!(view.nodes().len(), 2);
        assert_eq!(
            view.source_status(),
            Some(BillCalculationStatus::ProvisionalUnverified)
        );
        assert!(!view.ownership_complete());
        assert!(!view.attribution_complete());
        assert!(!view.is_complete());

        let resource = view
            .nodes()
            .iter()
            .find(|node| {
                nodes
                    .first()
                    .is_some_and(|first| node.resource() == Some(first))
            })
            .ok_or("matched CUR spend was not mapped to its resource")?;
        assert_eq!(
            resource.amounts(),
            &[Money::new(12_500_000_000, Currency::USD)]
        );
        assert_eq!(resource.ownership(), Some(OwnershipStatus::Unknown));
        assert_eq!(resource.line_count(), 1);

        let unattributed = view
            .unattributed()
            .ok_or("CUR spend without a resource ID lost its aggregate node")?;
        assert!(unattributed.is_unattributed());
        assert_eq!(unattributed.resource(), None);
        assert_eq!(unattributed.ownership(), None);
        assert_eq!(
            unattributed.amounts(),
            &[
                Money::new(2_500_000_000, Currency::EUR),
                Money::new(7_500_000_000, Currency::USD),
            ]
        );
        assert_eq!(unattributed.line_count(), 2);

        let repeated = project_financial(&ProjectionInput {
            source_id: "financial-accepted",
            rows: &rows,
            catalog: &catalog,
            graph,
            index,
            ownership: &ownership,
        })?;
        assert_eq!(view, repeated);

        let mut publication = FinancialPublication::default();
        publication.replace(&ProjectionInput {
            source_id: "financial-accepted",
            rows: &rows,
            catalog: &catalog,
            graph,
            index,
            ownership: &ownership,
        })?;
        assert_eq!(publication.get(), Some(&view));
        publication.replace(&ProjectionInput {
            source_id: "financial-accepted",
            rows: &rows,
            catalog: &catalog,
            graph,
            index,
            ownership: &ownership,
        })?;
        assert_eq!(publication.get(), Some(&repeated));

        let scene = prepare_published_financial_scene(&publication, graph)?
            .ok_or("accepted financial publication did not reach the export scene")?;
        assert_eq!(scene.financial(), Some(&view));
        let output = render_mermaid(&scene, RenderLimits::default())?;
        assert_eq!(output, render_mermaid(&scene, RenderLimits::default())?);
        assert!(output.contains("USD 12500000000 scaled-units"));
        assert!(output.contains("EUR 2500000000 scaled-units"));
        assert!(output.contains("USD 7500000000 scaled-units"));
        assert!(output.contains("nunattributed[\"Unattributed CUR"));
        assert!(output.contains("provisional-unverified"));
        assert!(output.contains("validated-rows-without-authenticated-source"));
        let parsed = mermaid_oracle::parse(&output)?;
        assert_eq!(parsed.nodes.len(), 2);
        assert_eq!(parsed.links.len(), 1);
        let resource_id =
            mermaid_oracle::identity_id(nodes.first().ok_or("fixture resource missing")?);
        let resource_label = parsed
            .labels
            .get(&resource_id)
            .ok_or("attributed resource label missing")?;
        assert!(resource_label.contains("USD 12500000000 scaled-units"));
        assert!(!resource_label.contains("EUR 2500000000 scaled-units"));
        assert!(!resource_label.contains("USD 7500000000 scaled-units"));
        let unattributed_label = parsed
            .labels
            .get("nunattributed")
            .ok_or("unattributed aggregate label missing")?;
        assert!(unattributed_label.contains("EUR 2500000000 scaled-units"));
        assert!(unattributed_label.contains("USD 7500000000 scaled-units"));
        assert!(!unattributed_label.contains("USD 12500000000 scaled-units"));
        assert!(matches!(
            render_html(&scene, HtmlRenderLimits::default()),
            Err(HtmlRenderError::FinancialProjectionUnsupported)
        ));
        Ok(())
    })
}

#[test]
fn financial_projection_rejects_partial_coverage_without_publication() -> Result<(), Box<dyn Error>>
{
    with_graph_coverage(SnapshotCoverage::Partial, |graph, index, nodes, _| {
        let catalog = catalog()?;
        let owner = AccountId::parse(ACCOUNT)?;
        let resource = nodes.first().ok_or("fixture resource missing")?;
        let ownership_rows = [OwnershipEvidence::Resolved {
            resource,
            owner: &owner,
            source: EdgeSource::ReviewedRule,
        }];
        let ownership = OwnershipView::from_graph(graph, &ownership_rows)?;
        let rows = [row(1, Some(ID), "1.0000000000")];
        let view = project_financial(&ProjectionInput {
            source_id: "financial-partial-coverage",
            rows: &rows,
            catalog: &catalog,
            graph,
            index,
            ownership: &ownership,
        })?;
        assert_eq!(view.graph_coverage(), SnapshotCoverage::Partial);
        assert!(!view.ownership_complete());
        assert!(!view.is_complete());
        assert_eq!(view.availability(), FinancialAvailability::Available);
        let resource_node = view.nodes().first().ok_or("partial graph spend missing")?;
        assert_eq!(
            resource_node.ownership(),
            Some(OwnershipStatus::VerifiedOwner)
        );
        assert_eq!(
            resource_node.amounts(),
            &[Money::new(10_000_000_000, Currency::USD)]
        );
        Ok(())
    })
}

#[test]
fn partial_graph_unique_matches_do_not_certify_complete_financial_attribution()
-> Result<(), Box<dyn Error>> {
    with_graph_coverage(SnapshotCoverage::Partial, |graph, index, _nodes, _| {
        let catalog = catalog()?;
        let rows = [row(1, Some(ID), "1.0000000000")];
        let file = BillFile::ingest("financial-partial-unique-match", &rows)?;
        let bill = reconcile_bill(std::slice::from_ref(&file))?;
        let report = attribute_reconciliation(&bill, &catalog, graph, index)?;

        assert_eq!(report.matched_count(), 1);
        assert_eq!(report.unresolved_count(), 0);
        assert!(!report.is_complete_attribution());

        let coverage = assess_attribution_coverage(AttributionCoverageInput::Reconciled(&report))?;
        assert_eq!(coverage.state(), AttributionCoverageState::Partial);
        assert_eq!(coverage.is_complete_attribution(), Some(false));
        let mut builder = ViewBuilder::new();
        builder.publish_finance_attribution(&coverage)?;
        let encoded = encode_assessment_json(&builder.finish())?;
        let decoded = decode_assessment_json(&encoded)?;
        let published = decoded
            .finance_attribution()
            .ok_or("partial financial attribution was not published")?;
        assert_eq!(published["state"], "partial");
        assert_eq!(published["graph_coverage"], "partial");
        assert_eq!(published["complete_attribution"], false);

        let ownership = OwnershipView::from_graph(graph, &[])?;
        let view = project_financial(&ProjectionInput {
            source_id: "financial-partial-unique-match",
            rows: &rows,
            catalog: &catalog,
            graph,
            index,
            ownership: &ownership,
        })?;
        assert_eq!(view.graph_coverage(), SnapshotCoverage::Partial);
        assert_eq!(view.matched_count(), 1);
        assert_eq!(view.unresolved_count(), 0);
        assert!(!view.attribution_complete());
        assert!(!view.is_complete());
        Ok(())
    })
}

fn publish_coverage_status(
    document: &mut serde_json::Value,
    status: &str,
) -> Result<(), Box<dyn Error>> {
    let finance = document
        .get_mut("finance_attribution")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or("finance attribution missing")?;
    finance.insert("graph_coverage".to_owned(), status.into());
    finance
        .get_mut("source")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or("finance attribution source missing")?
        .insert("graph_coverage".to_owned(), status.into());
    Ok(())
}

#[test]
fn unavailable_graph_coverage_remains_partial_in_finance_json_validation()
-> Result<(), Box<dyn Error>> {
    with_graph_coverage(SnapshotCoverage::Partial, |graph, index, _nodes, _| {
        let catalog = catalog()?;
        let rows = [row(1, Some(ID), "1.0000000000")];
        let file = BillFile::ingest("financial-unavailable-coverage", &rows)?;
        let bill = reconcile_bill(std::slice::from_ref(&file))?;
        let report = attribute_reconciliation(&bill, &catalog, graph, index)?;
        let coverage = assess_attribution_coverage(AttributionCoverageInput::Reconciled(&report))?;
        let mut builder = ViewBuilder::new();
        builder.publish_finance_attribution(&coverage)?;
        let encoded = encode_assessment_json(&builder.finish())?;

        for status in ["failed", "unobserved"] {
            let mut document: serde_json::Value = serde_json::from_str(&encoded)?;
            publish_coverage_status(&mut document, status)?;
            let accepted = decode_assessment_json(&serde_json::to_string(&document)?)?;
            let published = accepted
                .finance_attribution()
                .ok_or("unavailable-coverage attribution was not accepted")?;
            assert_eq!(published["state"], "partial");
            assert_eq!(published["graph_coverage"], status);
            assert_eq!(published["complete_attribution"], false);

            let mut tampered: serde_json::Value = serde_json::from_str(&encoded)?;
            publish_coverage_status(&mut tampered, status)?;
            let finance = tampered
                .get_mut("finance_attribution")
                .and_then(serde_json::Value::as_object_mut)
                .ok_or("finance attribution missing")?;
            finance.insert("state".to_owned(), "complete".into());
            finance.insert("complete_attribution".to_owned(), true.into());
            assert!(decode_assessment_json(&serde_json::to_string(&tampered)?).is_err());
        }
        Ok(())
    })
}

#[test]
fn financial_scene_rejects_changed_graphs_and_proof_metadata() -> Result<(), Box<dyn Error>> {
    with_complete_graph(|graph, index, nodes, edges| {
        let catalog = catalog()?;
        let ownership = OwnershipView::from_graph(graph, &[])?;
        let rows = [
            row(1, Some(ID), "1.0000000000"),
            row(2, None, "0.5000000000"),
        ];
        let mut publication = FinancialPublication::default();
        publication.replace(&ProjectionInput {
            source_id: "financial-graph-binding",
            rows: &rows,
            catalog: &catalog,
            graph,
            index,
            ownership: &ownership,
        })?;
        let original_scene = prepare_published_financial_scene(&publication, graph)?
            .ok_or("original financial graph was not published")?;
        let baseline = render_mermaid(&original_scene, RenderLimits::default())?;
        assert!(baseline.contains("USD 10000000000 scaled-units"));
        assert!(baseline.contains("USD 5000000000 scaled-units"));

        let target = endpoint()?;
        let selector = Reference::new(
            &ReferenceScope::new(ACCOUNT, REGION, KIND),
            RelationTargetMode::CanonicalId,
            &[],
            ID,
            &[KIND],
        )?;
        let changed_edges = [ReferenceOutcome::resolved(
            target,
            &ReferenceRelation::new("changed-relation", EdgeSource::ReviewedRule),
            selector,
            target,
            &["changed-edge-evidence"],
        )?];
        let changed_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: graph.coverage(),
            nodes,
            edges: &changed_edges,
            evidence: &[],
        })?;
        assert_eq!(changed_graph.coverage(), graph.coverage());
        assert_eq!(changed_graph.nodes(), graph.nodes());
        assert_ne!(changed_graph.edges(), graph.edges());
        assert!(matches!(
            prepare_published_financial_scene(&publication, &changed_graph),
            Err(LayoutError::GraphRejected)
        ));
        let original_edge = graph.edges().first().ok_or("fixture graph has no edges")?;
        let metadata_observation =
            Observation::new(key()?, observation_record()?, &Exclusions::none(), None)?;
        let metadata_entries = [EndpointEvidence::new(&metadata_observation, &[])];
        let metadata_authority = aib05_fixture::authority(1, 2)?;
        metadata_authority.validate()?;
        let (metadata_directory, metadata_file) =
            aib05_fixture::census_image(&metadata_entries, &metadata_authority)?;
        let metadata_census =
            EndpointEvidenceSet::new(&metadata_entries, &metadata_directory, &metadata_file)?;
        let partial_edges = [ReferenceOutcome::resolved_with_evidence(
            original_edge.from(),
            &ReferenceRelation::new(original_edge.relation(), original_edge.provenance()),
            original_edge.target().clone(),
            target,
            &(&metadata_census, EVIDENCE_KEY),
        )?];
        let changed_coverage_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Partial,
            nodes,
            edges: &partial_edges,
            evidence: &[],
        })?;
        assert!(matches!(
            prepare_published_financial_scene(&publication, &changed_coverage_graph),
            Err(LayoutError::GraphRejected)
        ));
        let coverage_owner = AccountId::parse(ACCOUNT)?;
        let changed_coverage_owner = [OwnershipEvidence::Resolved {
            resource: nodes.first().ok_or("fixture resource missing")?,
            owner: &coverage_owner,
            source: EdgeSource::ReviewedRule,
        }];
        let changed_coverage_ownership =
            OwnershipView::from_graph(&changed_coverage_graph, &changed_coverage_owner)?;
        assert!(matches!(
            project_financial(&ProjectionInput {
                source_id: "financial-changed-ownership-coverage",
                rows: &rows,
                catalog: &catalog,
                graph,
                index,
                ownership: &changed_coverage_ownership,
            }),
            Err(FinancialProjectionError::OwnershipGraphMismatch)
        ));
        let mut rejected_coverage_publication = FinancialPublication::default();
        assert!(matches!(
            rejected_coverage_publication.replace(&ProjectionInput {
                source_id: "financial-changed-ownership-coverage",
                rows: &rows,
                catalog: &catalog,
                graph,
                index,
                ownership: &changed_coverage_ownership,
            }),
            Err(FinancialProjectionError::OwnershipGraphMismatch)
        ));
        assert!(rejected_coverage_publication.get().is_none());

        let changed_metadata_edges = [ReferenceOutcome::resolved_with_evidence(
            original_edge.from(),
            &ReferenceRelation::new(original_edge.relation(), original_edge.provenance()),
            original_edge.target().clone(),
            target,
            &(&metadata_census, EVIDENCE_KEY),
        )?];
        assert!(changed_metadata_edges[0].eq(&**original_edge));
        assert!(
            !changed_metadata_edges[0]
                .evidence_keys()
                .iter()
                .any(|key| *key == "changed-edge-evidence")
        );
        assert_eq!(
            changed_metadata_edges[0].resolution(),
            ResolutionStatus::VerifiedResolved
        );
        let changed_metadata_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: graph.coverage(),
            nodes,
            edges: &changed_metadata_edges,
            evidence: &[],
        })?;
        assert_eq!(changed_metadata_graph.edges(), graph.edges());
        assert!(matches!(
            prepare_published_financial_scene(&publication, &changed_metadata_graph),
            Err(LayoutError::GraphRejected)
        ));
        let changed_verified_relation_edges = [ReferenceOutcome::resolved_with_evidence(
            original_edge.from(),
            &ReferenceRelation::new("changed-relation", original_edge.provenance()),
            original_edge.target().clone(),
            target,
            &(&metadata_census, EVIDENCE_KEY),
        )?];
        assert_eq!(
            changed_verified_relation_edges[0].resolution(),
            ResolutionStatus::VerifiedResolved
        );
        assert_eq!(
            changed_verified_relation_edges[0].evidence_keys(),
            original_edge.evidence_keys()
        );
        assert!(!changed_verified_relation_edges[0].eq(&**original_edge));
        let changed_verified_relation_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: graph.coverage(),
            nodes,
            edges: &changed_verified_relation_edges,
            evidence: &[],
        })?;
        assert!(matches!(
            prepare_published_financial_scene(&publication, &changed_verified_relation_graph),
            Err(LayoutError::GraphRejected)
        ));

        let changed_verified_original = graph
            .edges()
            .first()
            .copied()
            .ok_or("fixture graph has no edges")?;
        let Resolution::Resolved(changed_verified_target) =
            changed_verified_original.claimed_resolution()
        else {
            return Err("expected a resolved graph edge".into());
        };
        let changed_verified_edges = [ReferenceOutcome::resolved_with_evidence(
            changed_verified_original.from(),
            &ReferenceRelation::new(
                changed_verified_original.relation(),
                changed_verified_original.provenance(),
            ),
            changed_verified_original.target().clone(),
            *changed_verified_target,
            &(&metadata_census, &["changed-edge-evidence"]),
        )?];
        assert_ne!(changed_verified_edges[0], *changed_verified_original);
        assert_eq!(
            changed_verified_edges[0].resolution(),
            ResolutionStatus::VerifiedResolved
        );
        let changed_verified_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: graph.coverage(),
            nodes,
            edges: &changed_verified_edges,
            evidence: &[],
        })?;
        assert!(matches!(
            prepare_published_financial_scene(&publication, &changed_verified_graph),
            Err(LayoutError::GraphRejected)
        ));
        assert!(matches!(
            changed_verified_graph
                .edges()
                .first()
                .map(|edge| edge.resolution()),
            Some(ResolutionStatus::VerifiedResolved)
        ));
        let original_edge = graph
            .edges()
            .first()
            .copied()
            .ok_or("fixture graph has no edges")?;
        let Resolution::Resolved(resolved_target) = original_edge.claimed_resolution() else {
            return Err("expected a resolved graph edge".into());
        };
        let unverified_edges = [ReferenceOutcome::resolved(
            original_edge.from(),
            &ReferenceRelation::new(original_edge.relation(), original_edge.provenance()),
            original_edge.target().clone(),
            *resolved_target,
            original_edge.evidence_keys(),
        )?];
        assert_eq!(
            original_edge.resolution(),
            ResolutionStatus::VerifiedResolved
        );
        assert_eq!(
            unverified_edges[0].resolution(),
            ResolutionStatus::UnverifiedClaim
        );
        assert_eq!(&unverified_edges[0], original_edge);
        let unverified_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: graph.coverage(),
            nodes,
            edges: &unverified_edges,
            evidence: &[],
        })?;
        assert_eq!(unverified_graph.coverage(), graph.coverage());
        assert_eq!(unverified_graph.nodes(), graph.nodes());
        assert_eq!(unverified_graph.edges(), graph.edges());
        assert!(matches!(
            unverified_graph
                .edges()
                .first()
                .map(|edge| edge.resolution()),
            Some(ResolutionStatus::UnverifiedClaim)
        ));
        assert!(matches!(
            changed_metadata_graph
                .edges()
                .first()
                .map(|edge| edge.resolution()),
            Some(ResolutionStatus::VerifiedResolved)
        ));
        assert_eq!(unverified_graph.evidence(), graph.evidence());
        assert!(matches!(
            prepare_published_financial_scene(&publication, &unverified_graph),
            Err(LayoutError::GraphRejected)
        ));
        let unverified_ownership = OwnershipView::from_graph(&unverified_graph, &[])?;
        assert!(matches!(
            project_financial(&ProjectionInput {
                source_id: "financial-changed-ownership-nodes",
                rows: &rows,
                catalog: &catalog,
                graph,
                index,
                ownership: &unverified_ownership,
            }),
            Err(FinancialProjectionError::OwnershipGraphMismatch)
        ));
        let mut rejected_nodes_publication = FinancialPublication::default();
        assert!(matches!(
            rejected_nodes_publication.replace(&ProjectionInput {
                source_id: "financial-changed-ownership-nodes",
                rows: &rows,
                catalog: &catalog,
                graph,
                index,
                ownership: &unverified_ownership,
            }),
            Err(FinancialProjectionError::OwnershipGraphMismatch)
        ));
        assert!(rejected_nodes_publication.get().is_none());

        let mut additional = key()?;
        additional.id = ResourceId::parse("i-superset")?;
        let mut superset_nodes = nodes.to_vec();
        superset_nodes.push(additional);
        let superset_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: graph.coverage(),
            nodes: &superset_nodes,
            edges,
            evidence: &[],
        })?;
        assert_eq!(superset_graph.coverage(), graph.coverage());
        assert_eq!(superset_graph.edges(), graph.edges());
        assert_eq!(superset_graph.nodes().len(), graph.nodes().len() + 1);
        assert!(
            graph
                .nodes()
                .iter()
                .all(|node| superset_graph.nodes().contains(node))
        );
        assert!(matches!(
            prepare_published_financial_scene(&publication, &superset_graph),
            Err(LayoutError::GraphRejected)
        ));
        let superset_owner = AccountId::parse(ACCOUNT)?;
        let superset_resource = superset_nodes.first().ok_or("superset resource missing")?;
        let superset_ownership_evidence = [OwnershipEvidence::Resolved {
            resource: superset_resource,
            owner: &superset_owner,
            source: EdgeSource::ReviewedRule,
        }];
        let superset_ownership =
            OwnershipView::from_graph(&superset_graph, &superset_ownership_evidence)?;
        assert!(matches!(
            project_financial(&ProjectionInput {
                source_id: "financial-changed-ownership-nodes",
                rows: &rows,
                catalog: &catalog,
                graph,
                index,
                ownership: &superset_ownership,
            }),
            Err(FinancialProjectionError::OwnershipGraphMismatch)
        ));
        let mut rejected_superset_publication = FinancialPublication::default();
        assert!(matches!(
            rejected_superset_publication.replace(&ProjectionInput {
                source_id: "financial-changed-ownership-nodes",
                rows: &rows,
                catalog: &catalog,
                graph,
                index,
                ownership: &superset_ownership,
            }),
            Err(FinancialProjectionError::OwnershipGraphMismatch)
        ));
        assert!(rejected_superset_publication.get().is_none());

        assert_eq!(
            render_mermaid(&original_scene, RenderLimits::default())?,
            baseline
        );
        Ok(())
    })
}

#[test]
fn invalid_and_missing_amounts_clear_prior_publication_and_recover() -> Result<(), Box<dyn Error>> {
    with_complete_graph(|graph, index, nodes, _edges| {
        let catalog = catalog()?;
        let owner = AccountId::parse(ACCOUNT)?;
        let resource = nodes.first().ok_or("fixture resource missing")?;
        let ownership_rows = [OwnershipEvidence::Resolved {
            resource,
            owner: &owner,
            source: EdgeSource::ReviewedRule,
        }];
        let ownership = OwnershipView::from_graph(graph, &ownership_rows)?;
        let valid = [row(1, Some(ID), "1.0000000000")];
        let invalid = [row(2, Some(ID), "1e3")];
        let mut fresh = FinancialPublication::default();
        let error = fresh
            .replace(&ProjectionInput {
                source_id: "financial-fresh-invalid",
                rows: &invalid,
                catalog: &catalog,
                graph,
                index,
                ownership: &ownership,
            })
            .err()
            .ok_or("a fresh publication must reject an invalid amount")?;
        assert!(matches!(
            error,
            FinancialProjectionError::Amount {
                row_number: 2,
                source: AmountError::Invalid,
            }
        ));
        assert!(fresh.get().is_none());
        assert!(prepare_published_financial_scene(&fresh, graph)?.is_none());

        let mut publication = FinancialPublication::default();
        publication.replace(&ProjectionInput {
            source_id: "financial-before-invalid",
            rows: &valid,
            catalog: &catalog,
            graph,
            index,
            ownership: &ownership,
        })?;
        let accepted = publication
            .get()
            .ok_or("valid CUR case was not published")?;
        assert_eq!(accepted.availability(), FinancialAvailability::Available);
        assert_eq!(accepted.matched_count(), 1);
        assert_eq!(accepted.unresolved_count(), 0);
        let accepted_line_count = accepted.line_count();

        let error = publication
            .replace(&ProjectionInput {
                source_id: "financial-invalid",
                rows: &invalid,
                catalog: &catalog,
                graph,
                index,
                ownership: &ownership,
            })
            .err()
            .ok_or("invalid CUR amount must be rejected")?;
        assert!(matches!(
            error,
            FinancialProjectionError::Amount {
                row_number: 2,
                source: AmountError::Invalid,
            }
        ));
        assert!(publication.get().is_none());
        assert!(prepare_published_financial_scene(&publication, graph)?.is_none());

        publication.replace(&ProjectionInput {
            source_id: "financial-before-missing",
            rows: &valid,
            catalog: &catalog,
            graph,
            index,
            ownership: &ownership,
        })?;
        let missing = [Cur2ExportRow {
            amount: None,
            ..row(3, Some(ID), "1.0000000000")
        }];
        let error = publication
            .replace(&ProjectionInput {
                source_id: "financial-missing",
                rows: &missing,
                catalog: &catalog,
                graph,
                index,
                ownership: &ownership,
            })
            .err()
            .ok_or("missing CUR amount must be rejected")?;
        assert!(matches!(
            error,
            FinancialProjectionError::Amount {
                row_number: 3,
                source: AmountError::Missing,
            }
        ));
        assert!(publication.get().is_none());
        assert!(prepare_published_financial_scene(&publication, graph)?.is_none());

        let recovered_rows = [
            row(4, Some(ID), "2.0000000000"),
            row(5, None, "0.7500000000"),
        ];
        publication.replace(&ProjectionInput {
            source_id: "financial-recovered",
            rows: &recovered_rows,
            catalog: &catalog,
            graph,
            index,
            ownership: &ownership,
        })?;
        let recovered = publication
            .get()
            .ok_or("valid recovery was not published")?;
        assert_eq!(recovered.availability(), FinancialAvailability::Available);
        assert_eq!(recovered.line_count(), 2);
        assert_eq!(recovered.matched_count(), 1);
        assert_eq!(recovered.unresolved_count(), 1);
        assert_ne!(recovered.line_count(), accepted_line_count);
        let recovered_node = recovered
            .nodes()
            .iter()
            .find(|node| node.resource() == Some(resource))
            .ok_or("recovered resource projection was omitted")?;
        assert_eq!(
            recovered_node.ownership(),
            Some(OwnershipStatus::VerifiedOwner)
        );
        assert_eq!(
            recovered_node.amounts(),
            &[Money::new(20_000_000_000, Currency::USD)]
        );
        let recovered_scene = prepare_published_financial_scene(&publication, graph)?
            .ok_or("recovered financial publication was not exportable")?;
        let recovered_output = render_mermaid(&recovered_scene, RenderLimits::default())?;
        assert!(recovered_output.contains("USD 20000000000 scaled-units"));
        assert!(recovered_output.contains("USD 7500000000 scaled-units"));
        assert!(!recovered_output.contains("USD 10000000000 scaled-units"));
        let recovered_unattributed = recovered
            .unattributed()
            .ok_or("recovered unattributed aggregate was omitted")?;
        assert_eq!(
            recovered_unattributed.amounts(),
            &[Money::new(7_500_000_000, Currency::USD)]
        );
        assert_ne!(recovered.line_count(), accepted_line_count);
        Ok(())
    })
}

#[test]
fn partial_coverage_is_not_complete_ownership() -> Result<(), Box<dyn Error>> {
    let owner = AccountId::parse(ACCOUNT)?;
    let resource = key()?;
    let nodes = [resource.clone()];
    let endpoint = endpoint()?;
    let observation = Observation::new(
        resource.clone(),
        observation_record()?,
        &Exclusions::none(),
        None,
    )?;
    let entries = [EndpointEvidence::new(&observation, &[])];
    let authority = aib05_fixture::authority(1, 1)?;
    authority.validate()?;
    let (directory, file) = aib05_fixture::census_image(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let edge = resolved_reference(endpoint, &census)?;
    let edges = [edge];
    let snapshot = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let graph = CanonicalGraph::from_snapshot(&snapshot)?;
    let scope_outcomes = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(endpoint, 1, &scope_outcomes, &edges[0])?
        .with_native_authority(&native, 0)?;
    let scopes = [scope];
    let index = graph.neighborhood_index(&scopes)?;
    let ownership_rows = [OwnershipEvidence::Resolved {
        resource: &nodes[0],
        owner: &owner,
        source: EdgeSource::ReviewedRule,
    }];
    let ownership = OwnershipView::from_graph(&graph, &ownership_rows)?;
    let rows = [row(1, Some(ID), "1.0000000000")];
    let view = project_financial(&ProjectionInput {
        source_id: "partial-coverage",
        rows: &rows,
        catalog: &catalog()?,
        graph: &graph,
        index: &index,
        ownership: &ownership,
    })?;
    assert_eq!(view.availability(), FinancialAvailability::Available);
    assert_eq!(view.graph_coverage(), SnapshotCoverage::Partial);
    assert!(!view.ownership_complete());
    assert!(!view.is_complete());
    let resource_node = view
        .nodes()
        .iter()
        .find(|node| node.resource() == Some(&nodes[0]))
        .ok_or("partial graph resource projection was omitted")?;
    assert_eq!(
        resource_node.ownership(),
        Some(OwnershipStatus::VerifiedOwner)
    );
    assert_eq!(
        resource_node.amounts(),
        &[Money::new(10_000_000_000, Currency::USD)]
    );
    Ok(())
}

#[test]
fn model_only_ownership_evidence_remains_unknown() -> Result<(), Box<dyn Error>> {
    with_complete_graph(|graph, index, nodes, _edges| {
        let resource = nodes.first().ok_or("fixture resource missing")?;
        let ownership_rows = [OwnershipEvidence::Unresolved {
            resource,
            source: EdgeSource::Model,
        }];
        let ownership = OwnershipView::from_graph(graph, &ownership_rows)?;
        let rows = [row(1, Some(ID), "1.0000000000")];
        let view = project_financial(&ProjectionInput {
            source_id: "model-only-ownership",
            rows: &rows,
            catalog: &catalog()?,
            graph,
            index,
            ownership: &ownership,
        })?;
        assert!(!view.ownership_complete());
        let resource_node = view
            .nodes()
            .iter()
            .find(|node| node.resource() == Some(resource))
            .ok_or("model-only resource projection was omitted")?;
        assert_eq!(resource_node.ownership(), Some(OwnershipStatus::Unknown));
        Ok(())
    })
}

#[test]
fn ownership_view_must_match_graph_coverage_and_nodes() -> Result<(), Box<dyn Error>> {
    with_complete_graph(|graph, index, nodes, edges| {
        let catalog = catalog()?;
        let rows = [row(1, Some(ID), "1.0000000000")];
        let mut additional = key()?;
        additional.id = ResourceId::parse("i-ownership-extra")?;
        let mut superset_nodes = nodes.to_vec();
        superset_nodes.push(additional);
        let node_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: graph.coverage(),
            nodes: &superset_nodes,
            edges,
            evidence: &[],
        })?;
        let owner = AccountId::parse(ACCOUNT)?;
        let node_ownership_rows = [OwnershipEvidence::Resolved {
            resource: superset_nodes.first().ok_or("fixture resource missing")?,
            owner: &owner,
            source: EdgeSource::ReviewedRule,
        }];
        let node_ownership = OwnershipView::from_graph(&node_graph, &node_ownership_rows)?;
        let mut node_publication = FinancialPublication::default();
        assert!(matches!(
            project_financial(&ProjectionInput {
                source_id: "ownership-node-mismatch",
                rows: &rows,
                catalog: &catalog,
                graph,
                index,
                ownership: &node_ownership,
            }),
            Err(FinancialProjectionError::OwnershipGraphMismatch)
        ));
        assert!(matches!(
            node_publication.replace(&ProjectionInput {
                source_id: "ownership-node-mismatch",
                rows: &rows,
                catalog: &catalog,
                graph,
                index,
                ownership: &node_ownership,
            }),
            Err(FinancialProjectionError::OwnershipGraphMismatch)
        ));
        assert!(node_publication.get().is_none());

        let partial_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Partial,
            nodes,
            edges,
            evidence: &[],
        })?;
        let coverage_ownership_rows = [OwnershipEvidence::Resolved {
            resource: nodes.first().ok_or("fixture resource missing")?,
            owner: &owner,
            source: EdgeSource::ReviewedRule,
        }];
        let coverage_ownership =
            OwnershipView::from_graph(&partial_graph, &coverage_ownership_rows)?;
        let mut coverage_publication = FinancialPublication::default();
        assert!(matches!(
            project_financial(&ProjectionInput {
                source_id: "ownership-coverage-mismatch",
                rows: &rows,
                catalog: &catalog,
                graph,
                index,
                ownership: &coverage_ownership,
            }),
            Err(FinancialProjectionError::OwnershipGraphMismatch)
        ));
        assert!(matches!(
            coverage_publication.replace(&ProjectionInput {
                source_id: "ownership-coverage-mismatch",
                rows: &rows,
                catalog: &catalog,
                graph,
                index,
                ownership: &coverage_ownership,
            }),
            Err(FinancialProjectionError::OwnershipGraphMismatch)
        ));
        assert!(coverage_publication.get().is_none());
        Ok(())
    })
}

#[test]
fn no_cur_lines_publish_unavailable_instead_of_a_zero_cost_graph() -> Result<(), Box<dyn Error>> {
    with_complete_graph(|graph, index, _nodes, _edges| {
        let catalog = catalog()?;
        let ownership = OwnershipView::from_graph(graph, &[])?;
        let valid = [row(1, Some(ID), "1.0000000000")];
        let empty = [];
        let mut publication = FinancialPublication::default();
        publication.replace(&ProjectionInput {
            source_id: "financial-before-empty",
            rows: &valid,
            catalog: &catalog,
            graph,
            index,
            ownership: &ownership,
        })?;
        let accepted = publication
            .get()
            .ok_or("valid pre-boundary case was not published")?;
        assert_eq!(accepted.line_count(), 1);

        publication.replace(&ProjectionInput {
            source_id: "financial-empty",
            rows: &empty,
            catalog: &catalog,
            graph,
            index,
            ownership: &ownership,
        })?;
        let unavailable = publication
            .get()
            .ok_or("empty CUR input did not publish its unavailable state")?;
        assert_eq!(
            unavailable.availability(),
            FinancialAvailability::Unavailable
        );
        assert!(unavailable.nodes().is_empty());
        assert!(unavailable.unattributed().is_none());
        assert_eq!(unavailable.line_count(), 0);
        assert_eq!(unavailable.source_status(), None);
        assert!(!unavailable.is_complete());

        let scene = prepare_published_financial_scene(&publication, graph)?
            .ok_or("unavailable financial publication did not reach the export scene")?;
        let output = render_mermaid(&scene, RenderLimits::default())?;
        assert!(output.contains("FINANCIAL_UNAVAILABLE"));
        assert!(output.contains("spend is unknown, not zero"));
        assert!(!output.contains("scaled-units"));
        Ok(())
    })
}

#[test]
fn provisional_unauthenticated_source_prevents_complete_certification() -> Result<(), Box<dyn Error>>
{
    with_complete_graph(|graph, index, nodes, _edges| {
        let catalog = catalog()?;
        let resource = nodes.first().ok_or("fixture resource missing")?;
        let ownership_rows = [OwnershipEvidence::Resolved {
            resource,
            owner: &resource.account,
            source: EdgeSource::ReviewedRule,
        }];
        let ownership = OwnershipView::from_graph(graph, &ownership_rows)?;
        let rows = [row(1, Some(ID), "1.0000000000")];
        let view = project_financial(&ProjectionInput {
            source_id: "financial-provisional",
            rows: &rows,
            catalog: &catalog,
            graph,
            index,
            ownership: &ownership,
        })?;

        assert_eq!(view.graph_coverage(), SnapshotCoverage::Complete);
        assert!(view.ownership_complete());
        assert!(view.attribution_complete());
        assert_eq!(
            view.source_status(),
            Some(BillCalculationStatus::ProvisionalUnverified)
        );
        assert_eq!(
            view.source_qualification(),
            Some(BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource)
        );
        let projected_resource = view
            .nodes()
            .iter()
            .find(|node| node.resource() == Some(resource))
            .ok_or("provisional resource projection was omitted")?;
        assert_eq!(
            projected_resource.ownership(),
            Some(OwnershipStatus::VerifiedOwner)
        );
        assert!(!view.is_complete());
        Ok(())
    })
}
