mod decision;

pub use decision::{AmountError, FinancialAvailability};

use super::graph::{CanonicalGraph, NeighborhoodAssessmentIndex, SnapshotCoverage};
use super::ownership::{OwnershipStatus, OwnershipView};
use crate::evidence::fact::Finding;
use crate::finance::bill::{
    BillCalculationStatus, BillError, BillEvidenceQualification, BillFile, reconcile_bill,
};
use crate::finance::cur_attribution::{
    Attribution, AttributionError, AttributionReport, attribute_reconciliation,
};
use crate::finance::cur_line::CurParseError;
use crate::finance::cur2_adapter::{Cur2AdapterError, Cur2ExportRow, FieldState, RequiredField};
use crate::prices::p01::{Money, PriceError};
use crate::snapshot::s05::ReferenceOutcome;
use decision::{AmountInput, CurLineAttribution, class_for_attribution, classify_amount};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::ResourceKey;
use std::cmp::Ordering;
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FinancialProjectionError<'rows> {
    #[error("CUR row {row_number} has a rejected amount: {source}")]
    Amount {
        row_number: usize,
        source: AmountError,
    },
    #[error("bill ingestion or reconciliation rejected the CUR file: {0}")]
    Bill(BillError<'rows>),
    #[error("reconciliation attribution failed: {0}")]
    Attribution(AttributionError),
    #[error("amount accumulation overflowed: {0}")]
    Price(PriceError),
    #[error("financial ownership view is not bound to the supplied canonical graph")]
    OwnershipGraphMismatch,
    #[error("attributed CUR resource is outside the canonical graph: {0:?}")]
    ResourceOutsideGraph(ResourceKey),
    #[error("financial projection allocation failed")]
    Allocation,
    #[error("financial projection line count overflow")]
    LineCountOverflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FinancialTarget<'data> {
    Resource(&'data ResourceKey),
    Unattributed,
}

#[derive(Debug, PartialEq)]
pub struct FinancialNode<'data> {
    target: FinancialTarget<'data>,
    amounts: Vec<Money>,
    ownership: Option<OwnershipStatus>,
    line_count: usize,
}

impl<'data> FinancialNode<'data> {
    pub fn resource(&self) -> Option<&'data ResourceKey> {
        match self.target {
            FinancialTarget::Resource(resource) => Some(resource),
            FinancialTarget::Unattributed => None,
        }
    }

    pub fn amounts(&self) -> &[Money] {
        &self.amounts
    }

    /// Aggregate spend has no resource ownership. Missing or unresolved
    /// resource ownership remains `Some(Unknown)`, never a negative owner.
    pub const fn ownership(&self) -> Option<OwnershipStatus> {
        self.ownership
    }

    pub const fn line_count(&self) -> usize {
        self.line_count
    }

    pub const fn is_unattributed(&self) -> bool {
        matches!(self.target, FinancialTarget::Unattributed)
    }
}

#[derive(Debug)]
struct GraphBinding<'data> {
    nodes: Vec<&'data ResourceKey>,
    edges: Vec<&'data ReferenceOutcome<'data>>,
    evidence: Vec<&'data Finding>,
}

impl<'data> GraphBinding<'data> {
    fn new<'rows>(graph: &CanonicalGraph<'data>) -> Result<Self, FinancialProjectionError<'rows>> {
        let mut nodes = Vec::new();
        nodes
            .try_reserve_exact(graph.nodes().len())
            .map_err(|_| FinancialProjectionError::Allocation)?;
        nodes.extend(graph.nodes().iter().copied());
        let mut edges = Vec::new();
        edges
            .try_reserve_exact(graph.edges().len())
            .map_err(|_| FinancialProjectionError::Allocation)?;
        edges.extend(graph.edges().iter().copied());
        let mut evidence = Vec::new();
        evidence
            .try_reserve_exact(graph.evidence().len())
            .map_err(|_| FinancialProjectionError::Allocation)?;
        evidence.extend(graph.evidence().iter().copied());
        Ok(Self {
            nodes,
            edges,
            evidence,
        })
    }

    fn edges_match(&self, edges: &[&'data ReferenceOutcome<'data>]) -> bool {
        self.edges.len() == edges.len()
            && self
                .edges
                .iter()
                .zip(edges)
                .all(|(bound, current)| *bound == *current && bound.proof_metadata_eq(current))
    }
}

impl<'data> PartialEq for GraphBinding<'data> {
    fn eq(&self, other: &Self) -> bool {
        self.nodes.as_slice() == other.nodes.as_slice()
            && self.edges_match(other.edges.as_slice())
            && self.evidence.as_slice() == other.evidence.as_slice()
    }
}

#[derive(Debug, PartialEq)]
pub struct FinancialView<'data> {
    availability: FinancialAvailability,
    nodes: Vec<FinancialNode<'data>>,
    graph_binding: GraphBinding<'data>,
    graph_coverage: SnapshotCoverage,
    ownership_complete: bool,
    attribution_complete: bool,
    line_count: usize,
    matched_count: usize,
    unresolved_count: usize,
    source_status: Option<BillCalculationStatus>,
    source_qualification: Option<BillEvidenceQualification>,
}

impl<'data> FinancialView<'data> {
    pub const fn availability(&self) -> FinancialAvailability {
        self.availability
    }

    pub fn nodes(&self) -> &[FinancialNode<'data>] {
        &self.nodes
    }

    pub fn unattributed(&self) -> Option<&FinancialNode<'data>> {
        self.nodes.iter().find(|node| node.is_unattributed())
    }

    pub const fn graph_coverage(&self) -> SnapshotCoverage {
        self.graph_coverage
    }

    pub(crate) fn is_bound_to_graph(&self, graph: &CanonicalGraph<'data>) -> bool {
        self.graph_coverage == graph.coverage()
            && self.graph_binding.nodes.as_slice() == graph.nodes()
            && self.graph_binding.edges_match(graph.edges())
            && self.graph_binding.evidence.as_slice() == graph.evidence()
    }

    pub const fn ownership_complete(&self) -> bool {
        self.ownership_complete
    }

    pub const fn attribution_complete(&self) -> bool {
        self.attribution_complete
    }

    pub const fn line_count(&self) -> usize {
        self.line_count
    }

    pub const fn matched_count(&self) -> usize {
        self.matched_count
    }

    pub const fn unresolved_count(&self) -> usize {
        self.unresolved_count
    }

    pub const fn source_status(&self) -> Option<BillCalculationStatus> {
        self.source_status
    }

    pub const fn source_qualification(&self) -> Option<BillEvidenceQualification> {
        self.source_qualification
    }

    pub const fn is_complete(&self) -> bool {
        matches!(self.availability, FinancialAvailability::Available)
            && matches!(self.graph_coverage, SnapshotCoverage::Complete)
            && self.ownership_complete
            && self.attribution_complete
            && source_is_authenticated(self.source_status, self.source_qualification)
    }

    fn unavailable<'rows>(
        graph: &CanonicalGraph<'data>,
        ownership: &OwnershipView<'data>,
    ) -> Result<Self, FinancialProjectionError<'rows>> {
        Ok(Self {
            availability: decision::availability(0),
            nodes: Vec::new(),
            graph_binding: GraphBinding::new(graph)?,
            graph_coverage: graph.coverage(),
            ownership_complete: ownership_is_complete(ownership),
            attribution_complete: false,
            line_count: 0,
            matched_count: 0,
            unresolved_count: 0,
            source_status: None,
            source_qualification: None,
        })
    }

    fn from_report<'rows>(
        report: &AttributionReport<'_, '_, 'data>,
        graph: &CanonicalGraph<'data>,
        ownership: &OwnershipView<'data>,
    ) -> Result<Self, FinancialProjectionError<'rows>> {
        let mut buckets: HashMap<FinancialTarget<'data>, AmountBucket> = HashMap::new();
        for contribution in report.contributions() {
            let (target, attribution) = match contribution.attribution() {
                Attribution::Matched(resource) => {
                    if !graph.nodes().contains(resource) {
                        return Err(FinancialProjectionError::ResourceOutsideGraph(
                            (*resource).clone(),
                        ));
                    }
                    (
                        FinancialTarget::Resource(resource),
                        CurLineAttribution::Matched,
                    )
                }
                Attribution::Unresolved(_) => (
                    FinancialTarget::Unattributed,
                    CurLineAttribution::Unresolved,
                ),
            };
            if !buckets.contains_key(&target) {
                buckets
                    .try_reserve(1)
                    .map_err(|_| FinancialProjectionError::Allocation)?;
            }
            let bucket = buckets.entry(target).or_default();
            bucket.add(
                contribution.source_row_number(),
                contribution.amount(),
                attribution,
            )?;
        }

        let mut nodes = Vec::new();
        nodes
            .try_reserve(buckets.len())
            .map_err(|_| FinancialProjectionError::Allocation)?;
        for (target, bucket) in buckets {
            let ownership = match target {
                FinancialTarget::Resource(resource) => {
                    Some(resource_ownership(ownership, resource))
                }
                FinancialTarget::Unattributed => None,
            };
            let mut amounts = bucket.amounts;
            amounts.sort_unstable_by_key(|amount| amount.currency().code());
            nodes.push(FinancialNode {
                target,
                amounts,
                ownership,
                line_count: bucket.line_count,
            });
        }
        nodes.sort_unstable_by(financial_node_order);

        Ok(Self {
            availability: decision::availability(report.line_count()),
            nodes,
            graph_binding: GraphBinding::new(graph)?,
            graph_coverage: graph.coverage(),
            ownership_complete: ownership_is_complete(ownership),
            attribution_complete: report.is_complete_attribution(),
            line_count: report.line_count(),
            matched_count: report.matched_count(),
            unresolved_count: report.unresolved_count(),
            source_status: Some(report.source_status()),
            source_qualification: Some(report.source_qualification()),
        })
    }
}

#[derive(Default)]
struct AmountBucket {
    amounts: Vec<Money>,
    line_count: usize,
}

impl AmountBucket {
    fn add<'rows>(
        &mut self,
        row_number: usize,
        amount: Money,
        attribution: CurLineAttribution,
    ) -> Result<(), FinancialProjectionError<'rows>> {
        let class = class_for_attribution(attribution);
        let delta = classify_amount(AmountInput::Valid(amount.scaled_units()), class)
            .map_err(|source| FinancialProjectionError::Amount { row_number, source })?;
        let projected = match class {
            decision::FinancialClass::Attributed => delta.attributed,
            decision::FinancialClass::Unattributed => delta.unattributed,
        };
        let projected = Money::new(projected, amount.currency());
        if let Some(current) = self
            .amounts
            .iter_mut()
            .find(|current| current.currency() == projected.currency())
        {
            *current = current
                .checked_add(projected)
                .map_err(FinancialProjectionError::Price)?;
        } else {
            self.amounts
                .try_reserve(1)
                .map_err(|_| FinancialProjectionError::Allocation)?;
            self.amounts.push(projected);
        }
        self.line_count = self
            .line_count
            .checked_add(1)
            .ok_or(FinancialProjectionError::LineCountOverflow)?;
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct FinancialPublication<'data> {
    view: Option<FinancialView<'data>>,
}

impl<'data> FinancialPublication<'data> {
    /// Clear first so every rejected replacement leaves no stale successful
    /// view and no partially aggregated nodes.
    pub fn replace<'rows, 'scope>(
        &mut self,
        source_id: &'rows str,
        rows: &[Cur2ExportRow<'data>],
        catalog: &RuntimeCatalog<'_>,
        graph: &CanonicalGraph<'data>,
        index: &NeighborhoodAssessmentIndex<'_, 'data, 'scope>,
        ownership: &OwnershipView<'data>,
    ) -> Result<(), FinancialProjectionError<'rows>> {
        self.view = None;
        let replacement = project_financial(source_id, rows, catalog, graph, index, ownership)?;
        self.view = Some(replacement);
        Ok(())
    }

    pub fn get(&self) -> Option<&FinancialView<'data>> {
        self.view.as_ref()
    }
}

/// Project normalized CUR2 export rows through the accepted bill and CUR
/// attribution consumers. This function performs no I/O and retains all
/// unresolved spend in a separate explicit aggregate node.
pub fn project_financial<'rows, 'data, 'scope>(
    source_id: &'rows str,
    rows: &[Cur2ExportRow<'data>],
    catalog: &RuntimeCatalog<'_>,
    graph: &CanonicalGraph<'data>,
    index: &NeighborhoodAssessmentIndex<'_, 'data, 'scope>,
    ownership: &OwnershipView<'data>,
) -> Result<FinancialView<'data>, FinancialProjectionError<'rows>> {
    validate_ownership_binding(graph, ownership)?;
    if rows.is_empty() {
        return FinancialView::unavailable(graph, ownership);
    }
    let file = BillFile::ingest(source_id, rows).map_err(map_bill_error)?;
    let bill = reconcile_bill(std::slice::from_ref(&file)).map_err(map_bill_error)?;
    let report = attribute_reconciliation(&bill, catalog, graph, index)
        .map_err(FinancialProjectionError::Attribution)?;
    FinancialView::from_report(&report, graph, ownership)
}

fn validate_ownership_binding<'rows>(
    graph: &CanonicalGraph<'_>,
    ownership: &OwnershipView<'_>,
) -> Result<(), FinancialProjectionError<'rows>> {
    if ownership.coverage() != graph.coverage() || ownership.nodes() != graph.nodes() {
        return Err(FinancialProjectionError::OwnershipGraphMismatch);
    }
    Ok(())
}

const fn source_is_authenticated(
    status: Option<BillCalculationStatus>,
    qualification: Option<BillEvidenceQualification>,
) -> bool {
    // No authenticated source status exists yet. Keep this exhaustive so a
    // future status must make an explicit certification decision.
    match (status, qualification) {
        (
            Some(BillCalculationStatus::ProvisionalUnverified),
            Some(BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource),
        )
        | (Some(BillCalculationStatus::ProvisionalUnverified), None)
        | (None, Some(BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource))
        | (None, None) => false,
    }
}

fn ownership_is_complete(ownership: &OwnershipView<'_>) -> bool {
    matches!(ownership.coverage(), SnapshotCoverage::Complete)
        && ownership.unresolved().resources().is_empty()
}

fn resource_ownership(ownership: &OwnershipView<'_>, resource: &ResourceKey) -> OwnershipStatus {
    if ownership
        .owner_groups()
        .iter()
        .any(|group| group.resources().contains(&resource))
    {
        OwnershipStatus::VerifiedOwner
    } else {
        OwnershipStatus::Unknown
    }
}

fn financial_node_order(left: &FinancialNode<'_>, right: &FinancialNode<'_>) -> Ordering {
    match (&left.target, &right.target) {
        (FinancialTarget::Resource(left), FinancialTarget::Resource(right)) => left.cmp(right),
        (FinancialTarget::Resource(_), FinancialTarget::Unattributed) => Ordering::Less,
        (FinancialTarget::Unattributed, FinancialTarget::Resource(_)) => Ordering::Greater,
        (FinancialTarget::Unattributed, FinancialTarget::Unattributed) => Ordering::Equal,
    }
}

fn amount_fault(error: &BillError<'_>) -> Option<(usize, AmountInput)> {
    let BillError::Cur2Adapter(error) = error else {
        return None;
    };
    match error {
        Cur2AdapterError::InvalidRequiredField {
            row_number,
            field: RequiredField::Amount,
            state,
        } => Some((
            *row_number,
            if *state == FieldState::Missing {
                AmountInput::Missing
            } else {
                AmountInput::Invalid
            },
        )),
        Cur2AdapterError::InvalidValue {
            row_number,
            field: RequiredField::Amount,
        } => Some((*row_number, AmountInput::Invalid)),
        Cur2AdapterError::Normalization {
            row_number,
            source: CurParseError::InvalidAmount(_),
        } => Some((*row_number, AmountInput::Invalid)),
        _ => None,
    }
}

fn map_bill_error<'rows>(error: BillError<'rows>) -> FinancialProjectionError<'rows> {
    // `BillError<'rows>` is not `'static`, so it cannot be an implicit
    // `#[from]` source; keep the borrowed payload with this explicit mapping.
    if let Some((row_number, input)) = amount_fault(&error)
        && let Err(source) =
            classify_amount(input, class_for_attribution(CurLineAttribution::Unresolved))
    {
        return FinancialProjectionError::Amount { row_number, source };
    }
    FinancialProjectionError::Bill(error)
}
