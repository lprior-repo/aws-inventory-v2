mod decision;

pub use decision::{AmountError, FinancialAvailability};

use super::graph::{CanonicalGraph, NeighborhoodAssessmentIndex, SnapshotCoverage};
use super::ownership::{OwnershipStatus, OwnershipView};
use crate::evidence::fact::Finding;
use crate::finance::bill::{
    BillCalculationStatus, BillError, BillEvidenceQualification, BillFile, reconcile_bill,
};
use crate::finance::cur_attribution::{
    AttributedContribution, Attribution, AttributionError, AttributionReport,
    attribute_reconciliation,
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
    #[error(transparent)]
    Price(#[from] PriceError),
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

record! {
    #[derive(Debug, PartialEq)]
    pub struct FinancialNode<'data> {
        target: FinancialTarget<'data>,
        amounts: Vec<Money> => borrow &[Money],
        ownership: Option<OwnershipStatus> => const_value,
        line_count: usize => const_value,
    }
}

impl<'data> FinancialNode<'data> {
    #[must_use]
    pub fn resource(&self) -> Option<&'data ResourceKey> {
        match self.target {
            FinancialTarget::Resource(resource) => Some(resource),
            FinancialTarget::Unattributed => None,
        }
    }

    #[must_use]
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
        let mut nodes =
            crate::try_vec_exact(graph.nodes().len(), FinancialProjectionError::Allocation)?;
        nodes.extend(graph.nodes().iter().copied());
        let mut edges =
            crate::try_vec_exact(graph.edges().len(), FinancialProjectionError::Allocation)?;
        edges.extend(graph.edges().iter().copied());
        let mut evidence =
            crate::try_vec_exact(graph.evidence().len(), FinancialProjectionError::Allocation)?;
        evidence.extend(graph.evidence().iter().copied());
        Ok(Self {
            nodes,
            edges,
            evidence,
        })
    }

    fn edges_match(&self, edges: &[&'data ReferenceOutcome<'data>]) -> bool {
        reference_edges_match(&self.edges, edges)
    }
}

impl<'data> PartialEq for GraphBinding<'data> {
    fn eq(&self, other: &Self) -> bool {
        self.nodes.as_slice() == other.nodes.as_slice()
            && self.edges_match(other.edges.as_slice())
            && self.evidence.as_slice() == other.evidence.as_slice()
    }
}

record! {
    #[derive(Debug, PartialEq)]
    pub struct FinancialView<'data> {
        availability: FinancialAvailability => const_value,
        nodes: Vec<FinancialNode<'data>> => borrow &[FinancialNode<'data>],
        graph_binding: GraphBinding<'data>,
        graph_coverage: SnapshotCoverage,
        ownership_complete: bool => const_value,
        attribution_complete: bool => const_value,
        line_count: usize => const_value,
        matched_count: usize => const_value,
        unresolved_count: usize => const_value,
        source_status: Option<BillCalculationStatus> => const_value,
        source_qualification: Option<BillEvidenceQualification> => const_value,
    }
}

impl<'data> FinancialView<'data> {
    #[must_use]
    pub fn unattributed(&self) -> Option<&FinancialNode<'data>> {
        self.nodes.iter().find(|node| node.is_unattributed())
    }

    #[must_use]
    pub const fn graph_coverage(&self) -> SnapshotCoverage {
        self.graph_coverage
    }

    pub(crate) fn is_bound_to_graph(&self, graph: &CanonicalGraph<'data>) -> bool {
        self.graph_coverage == graph.coverage()
            && self.graph_binding.nodes.as_slice() == graph.nodes()
            && self.graph_binding.edges_match(graph.edges())
            && self.graph_binding.evidence.as_slice() == graph.evidence()
    }

    #[must_use]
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

    fn add_contribution<'rows>(
        buckets: &mut HashMap<FinancialTarget<'data>, AmountBucket>,
        graph: &CanonicalGraph<'data>,
        contribution: &AttributedContribution<'_, '_, 'data>,
    ) -> Result<(), FinancialProjectionError<'rows>> {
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
        Ok(())
    }

    fn from_report<'rows>(
        report: &AttributionReport<'_, '_, 'data>,
        graph: &CanonicalGraph<'data>,
        ownership: &OwnershipView<'data>,
    ) -> Result<Self, FinancialProjectionError<'rows>> {
        let mut buckets: HashMap<FinancialTarget<'data>, AmountBucket> = HashMap::new();
        for contribution in report.contributions() {
            Self::add_contribution(&mut buckets, graph, contribution)?;
        }

        let mut nodes = crate::try_vec(buckets.len(), FinancialProjectionError::Allocation)?;
        for (target, bucket) in buckets {
            let inner_ownership = match target {
                FinancialTarget::Resource(resource) => {
                    Some(resource_ownership(ownership, resource))
                }
                FinancialTarget::Unattributed => None,
            };
            let line_count = bucket.line_count;
            let amounts = bucket.totals()?;
            nodes.push(FinancialNode {
                target,
                amounts,
                ownership: inner_ownership,
                line_count,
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
        let delta = classify_amount(&AmountInput::Valid(amount.scaled_units()), class)
            .map_err(|source| FinancialProjectionError::Amount { row_number, source })?;
        let projected = match class {
            decision::FinancialClass::Attributed => delta.attributed,
            decision::FinancialClass::Unattributed => delta.unattributed,
        };
        let inner_projected = Money::new(projected, amount.currency());
        self.amounts
            .try_reserve(1)
            .map_err(|_| FinancialProjectionError::Allocation)?;
        self.amounts.push(inner_projected);
        self.line_count = self
            .line_count
            .checked_add(1)
            .ok_or(FinancialProjectionError::LineCountOverflow)?;
        Ok(())
    }

    fn totals<'rows>(mut self) -> Result<Vec<Money>, FinancialProjectionError<'rows>> {
        if self.amounts.len() <= 1 {
            return Ok(self.amounts);
        }
        self.amounts
            .sort_unstable_by_key(|amount| amount.currency().code());
        let mut totals = Vec::new();
        for group in self
            .amounts
            .chunk_by(|left, right| left.currency() == right.currency())
        {
            let first = group
                .first()
                .ok_or(FinancialProjectionError::Price(PriceError::Overflow))?;
            let units = crate::finance::account_allocation::exact_signed_sum(
                group.iter().map(|amount| amount.scaled_units()),
            )
            .ok_or(FinancialProjectionError::Price(PriceError::Overflow))?;
            totals
                .try_reserve(1)
                .map_err(|_| FinancialProjectionError::Allocation)?;
            totals.push(Money::new(units, first.currency()));
        }
        Ok(totals)
    }
}

pub struct ProjectionInput<'input, 'rows, 'data, 'scope, 'catalog, 'index> {
    pub source_id: &'rows str,
    pub rows: &'input [Cur2ExportRow<'data>],
    pub catalog: &'input RuntimeCatalog<'catalog>,
    pub graph: &'input CanonicalGraph<'data>,
    pub index: &'input NeighborhoodAssessmentIndex<'index, 'data, 'scope>,
    pub ownership: &'input OwnershipView<'data>,
}

#[derive(Debug, Default)]
pub struct FinancialPublication<'data> {
    view: Option<FinancialView<'data>>,
}

impl<'data> FinancialPublication<'data> {
    pub fn replace<'input, 'rows, 'scope, 'catalog, 'index>(
        &mut self,
        input: &ProjectionInput<'input, 'rows, 'data, 'scope, 'catalog, 'index>,
    ) -> Result<(), FinancialProjectionError<'rows>> {
        self.view = None;
        self.view = Some(project_financial(input)?);
        Ok(())
    }

    #[must_use]
    pub fn get(&self) -> Option<&FinancialView<'data>> {
        self.view.as_ref()
    }
}

pub fn project_financial<'input, 'rows, 'data, 'scope, 'catalog, 'index>(
    input: &ProjectionInput<'input, 'rows, 'data, 'scope, 'catalog, 'index>,
) -> Result<FinancialView<'data>, FinancialProjectionError<'rows>> {
    validate_ownership_binding(input.graph, input.ownership)?;
    if input.rows.is_empty() {
        return FinancialView::unavailable(input.graph, input.ownership);
    }
    let file =
        BillFile::ingest(input.source_id, input.rows).map_err(|error| map_bill_error(&error))?;
    let bill =
        reconcile_bill(std::slice::from_ref(&file)).map_err(|error| map_bill_error(&error))?;
    let report = attribute_reconciliation(&bill, input.catalog, input.graph, input.index)
        .map_err(FinancialProjectionError::Attribution)?;
    FinancialView::from_report(&report, input.graph, input.ownership)
}

fn validate_ownership_binding<'rows>(
    graph: &CanonicalGraph<'_>,
    ownership: &OwnershipView<'_>,
) -> Result<(), FinancialProjectionError<'rows>> {
    if ownership.coverage() != graph.coverage()
        || ownership.nodes() != graph.nodes()
        || !reference_edges_match(ownership.edges(), graph.edges())
        || ownership.evidence() != graph.evidence()
    {
        return Err(FinancialProjectionError::OwnershipGraphMismatch);
    }
    Ok(())
}

fn reference_edges_match(
    bound_edges: &[&ReferenceOutcome<'_>],
    current_edges: &[&ReferenceOutcome<'_>],
) -> bool {
    bound_edges.len() == current_edges.len()
        && bound_edges
            .iter()
            .zip(current_edges)
            .all(|(bound, current)| *bound == *current && bound.proof_metadata_eq(current))
}

const fn source_is_authenticated(
    status: Option<BillCalculationStatus>,
    qualification: Option<BillEvidenceQualification>,
) -> bool {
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
        (FinancialTarget::Resource(resource_left), FinancialTarget::Resource(resource_right)) => {
            resource_left.cmp(resource_right)
        }
        (FinancialTarget::Resource(_), FinancialTarget::Unattributed) => Ordering::Less,
        (FinancialTarget::Unattributed, FinancialTarget::Resource(_)) => Ordering::Greater,
        (FinancialTarget::Unattributed, FinancialTarget::Unattributed) => Ordering::Equal,
    }
}

fn amount_fault(error: &BillError<'_>) -> Option<(usize, AmountInput)> {
    let BillError::Cur2Adapter(cur2adapter_error) = error else {
        return None;
    };
    match cur2adapter_error {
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
        Cur2AdapterError::TooManyRows
        | Cur2AdapterError::AllocationFailure
        | Cur2AdapterError::InvalidRequiredField { .. }
        | Cur2AdapterError::InvalidValue { .. }
        | Cur2AdapterError::InvalidUsageAmount { .. }
        | Cur2AdapterError::InvalidAccount { .. }
        | Cur2AdapterError::InvalidReservation { .. }
        | Cur2AdapterError::ResourceMismatch { .. }
        | Cur2AdapterError::InvalidProductModel { .. }
        | Cur2AdapterError::Normalization { .. } => None,
    }
}

fn map_bill_error<'rows>(&error: &BillError<'rows>) -> FinancialProjectionError<'rows> {
    if let Some((row_number, input)) = amount_fault(&error)
        && let Err(source) = classify_amount(
            &input,
            class_for_attribution(CurLineAttribution::Unresolved),
        )
    {
        return FinancialProjectionError::Amount { row_number, source };
    }
    FinancialProjectionError::Bill(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prices::p01::Currency;

    #[test]
    fn financial_bucket_sums_signed_currency_groups_without_prefix_overflow()
    -> Result<(), FinancialProjectionError<'static>> {
        for units in [
            [i128::MAX, 1, -i128::MAX],
            [i128::MAX, -i128::MAX, 1],
            [1, i128::MAX, -i128::MAX],
            [1, -i128::MAX, i128::MAX],
            [-i128::MAX, i128::MAX, 1],
            [-i128::MAX, 1, i128::MAX],
        ] {
            let mut bucket = AmountBucket::default();
            for (index, current_units) in units.into_iter().enumerate() {
                bucket.add(
                    index,
                    Money::new(current_units, Currency::USD),
                    CurLineAttribution::Unresolved,
                )?;
            }
            bucket.add(
                3,
                Money::new(7, Currency::EUR),
                CurLineAttribution::Unresolved,
            )?;
            assert_eq!(bucket.line_count, 4);
            assert_eq!(
                bucket.totals()?,
                [Money::new(7, Currency::EUR), Money::new(1, Currency::USD)]
            );
        }
        Ok(())
    }

    #[test]
    fn financial_bucket_rejects_a_truly_unrepresentable_total()
    -> Result<(), FinancialProjectionError<'static>> {
        let mut bucket = AmountBucket::default();
        for (index, units) in [i128::MAX, 1].into_iter().enumerate() {
            bucket.add(
                index,
                Money::new(units, Currency::USD),
                CurLineAttribution::Matched,
            )?;
        }
        assert!(matches!(
            bucket.totals(),
            Err(FinancialProjectionError::Price(PriceError::Overflow))
        ));
        Ok(())
    }
}
