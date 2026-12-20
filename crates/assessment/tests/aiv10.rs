use inventory_assessment::evidence::edge::{NativeAuthorityEvidence, ScopeEvidence};
use inventory_assessment::finance::bill::{BillCalculationStatus, BillEvidenceQualification};
use inventory_assessment::finance::cur2_adapter::Cur2ExportRow;
use inventory_assessment::maps::financial::{
    AmountError, FinancialAvailability, FinancialProjectionError, FinancialPublication,
    project_financial,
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
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome, Resolution,
    ResolutionStatus,
};
use inventory_core::catalog::runtime::{RelationTargetMode, RuntimeCatalog};
use inventory_core::inventory::{
    AccountId, EdgeSource, Kind, Observation, Region, ResourceId, ResourceKey, ScopeOutcome,
};
use inventory_core::record::{Exclusions, FieldId, KeyRef, RecordBuilder, ValueRef};
use std::error::Error;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KIND: &str = "AWS::EC2::Instance";
const ID: &str = "i-0123ABcd";
const EVIDENCE_KEY: &[&str] = &["assessment-aiv10-reference"];

mod aib05_fixture;
#[path = "aiv22/oracle.rs"]
mod mermaid_oracle;

fn catalog() -> Result<RuntimeCatalog<'static>, Box<dyn Error>> {
    Ok(RuntimeCatalog::from_bytes(include_bytes!(
        "../../../catalog/aws-api.catalog"
    ))?)
}

fn key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(ACCOUNT)?,
        region: Region::parse(REGION)?,
        kind: Kind::parse(KIND)?,
        id: ResourceId::parse(ID)?,
    })
}

fn endpoint() -> Result<Endpoint<'static>, Box<dyn Error>> {
    Ok(Endpoint::new(ACCOUNT, REGION, KIND, ID)?)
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
        "attached-to",
        EdgeSource::ReviewedRule,
        Reference::new(
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::SelectedFields,
            &[101],
            ID,
            &[KIND],
        )?,
        target,
        census,
        EVIDENCE_KEY,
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

        let view = project_financial(
            "financial-accepted",
            &rows,
            &catalog,
            graph,
            index,
            &ownership,
        )?;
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

        let repeated = project_financial(
            "financial-accepted",
            &rows,
            &catalog,
            graph,
            index,
            &ownership,
        )?;
        assert_eq!(view, repeated);

        let mut publication = FinancialPublication::default();
        publication.replace(
            "financial-accepted",
            &rows,
            &catalog,
            graph,
            index,
            &ownership,
        )?;
        assert_eq!(publication.get(), Some(&view));
        publication.replace(
            "financial-accepted",
            &rows,
            &catalog,
            graph,
            index,
            &ownership,
        )?;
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
fn financial_scene_rejects_changed_graphs_and_proof_metadata() -> Result<(), Box<dyn Error>> {
    with_complete_graph(|graph, index, nodes, edges| {
        let catalog = catalog()?;
        let ownership = OwnershipView::from_graph(graph, &[])?;
        let rows = [
            row(1, Some(ID), "1.0000000000"),
            row(2, None, "0.5000000000"),
        ];
        let mut publication = FinancialPublication::default();
        publication.replace(
            "financial-graph-binding",
            &rows,
            &catalog,
            graph,
            index,
            &ownership,
        )?;
        let original_scene = prepare_published_financial_scene(&publication, graph)?
            .ok_or("original financial graph was not published")?;
        let baseline = render_mermaid(&original_scene, RenderLimits::default())?;
        assert!(baseline.contains("USD 10000000000 scaled-units"));
        assert!(baseline.contains("USD 5000000000 scaled-units"));

        let target = endpoint()?;
        let selector = Reference::new(
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::CanonicalId,
            &[],
            ID,
            &[KIND],
        )?;
        let changed_edges = [ReferenceOutcome::resolved(
            target,
            "changed-relation",
            EdgeSource::ReviewedRule,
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
            original_edge.relation(),
            original_edge.provenance(),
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
        assert_eq!(unverified_graph.evidence(), graph.evidence());
        assert!(matches!(
            prepare_published_financial_scene(&publication, &unverified_graph),
            Err(LayoutError::GraphRejected)
        ));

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

        assert_eq!(
            render_mermaid(&original_scene, RenderLimits::default())?,
            baseline
        );
        Ok(())
    })
}

#[test]
fn invalid_and_missing_amounts_clear_prior_publication_and_recover() -> Result<(), Box<dyn Error>> {
    with_complete_graph(|graph, index, _nodes, _edges| {
        let catalog = catalog()?;
        let ownership = OwnershipView::from_graph(graph, &[])?;
        let valid = [row(1, Some(ID), "1.0000000000")];
        let invalid = [row(2, Some(ID), "1e3")];
        let mut fresh = FinancialPublication::default();
        let error = fresh
            .replace(
                "financial-fresh-invalid",
                &invalid,
                &catalog,
                graph,
                index,
                &ownership,
            )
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
        publication.replace(
            "financial-before-invalid",
            &valid,
            &catalog,
            graph,
            index,
            &ownership,
        )?;
        let accepted = publication
            .get()
            .ok_or("valid CUR case was not published")?;
        assert_eq!(accepted.availability(), FinancialAvailability::Available);
        assert_eq!(accepted.matched_count(), 1);
        assert_eq!(accepted.unresolved_count(), 0);

        let error = publication
            .replace(
                "financial-invalid",
                &invalid,
                &catalog,
                graph,
                index,
                &ownership,
            )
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

        publication.replace(
            "financial-before-missing",
            &valid,
            &catalog,
            graph,
            index,
            &ownership,
        )?;
        let missing = [Cur2ExportRow {
            amount: None,
            ..row(3, Some(ID), "1.0000000000")
        }];
        let error = publication
            .replace(
                "financial-missing",
                &missing,
                &catalog,
                graph,
                index,
                &ownership,
            )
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

        publication.replace(
            "financial-recovered",
            &valid,
            &catalog,
            graph,
            index,
            &ownership,
        )?;
        let recovered = publication
            .get()
            .ok_or("valid recovery was not published")?;
        assert_eq!(recovered.availability(), FinancialAvailability::Available);
        assert_eq!(recovered.line_count(), 1);
        assert_eq!(recovered.matched_count(), 1);
        assert_eq!(recovered.unresolved_count(), 0);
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
        publication.replace(
            "financial-before-empty",
            &valid,
            &catalog,
            graph,
            index,
            &ownership,
        )?;
        let accepted = publication
            .get()
            .ok_or("valid pre-boundary case was not published")?;
        assert_eq!(accepted.line_count(), 1);

        publication.replace(
            "financial-empty",
            &empty,
            &catalog,
            graph,
            index,
            &ownership,
        )?;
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
            // Model-only ownership is intentionally treated as unknown; the
            // graph's reviewed-rule edge supplies the authoritative source the
            // completeness predicate requires.
            source: EdgeSource::ReviewedRule,
        }];
        let ownership = OwnershipView::from_graph(graph, &ownership_rows)?;
        let rows = [row(1, Some(ID), "1.0000000000")];
        let view = project_financial(
            "financial-provisional",
            &rows,
            &catalog,
            graph,
            index,
            &ownership,
        )?;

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
        assert!(!view.is_complete());
        Ok(())
    })
}
