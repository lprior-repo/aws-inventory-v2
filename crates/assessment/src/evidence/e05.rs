use crate::prices::p01::Money;
use inventory_core::inventory::{ResourceKey, ScopeOutcome};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

mod decision;

pub const MAX_RECOMMENDATIONS: usize = 4096;
pub const MAX_EVIDENCE_SOURCES: usize = 4096;
pub const MAX_SCOPES: usize = MAX_EVIDENCE_SOURCES;
pub const MAX_IDENTITY_BYTES: usize = 4096;
pub const MAX_OUTPUT_IDENTITY_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recommendation<'a> {
    pub resource: &'a ResourceKey,
    pub component: &'a str,
    pub interval_start_ms: i64,
    pub interval_end_ms: i64,
    pub alternative_group: &'a str,
    pub estimate: Estimate,
    pub verified: Option<Money>,
    pub eligible: bool,
    pub source_evidence: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estimate {
    Gross(Money),
    Incremental(Money),
    Uncertain(Money),
    Breakdown {
        gross: Money,
        incremental: Money,
        uncertain: Money,
    },
}

impl Estimate {
    #[must_use]
    pub fn amount(self) -> Money {
        match self {
            Self::Gross(amount) | Self::Incremental(amount) | Self::Uncertain(amount) => amount,
            Self::Breakdown { incremental, .. } => incremental,
        }
    }

    fn parts(self) -> (Option<Money>, Option<Money>, Option<Money>) {
        match self {
            Self::Gross(value) => (Some(value), None, None),
            Self::Incremental(value) => (None, Some(value), None),
            Self::Uncertain(value) => (None, None, Some(value)),
            Self::Breakdown {
                gross,
                incremental,
                uncertain,
            } => (Some(gross), Some(incremental), Some(uncertain)),
        }
    }

    fn priority(self) -> u8 {
        let (gross, incremental, uncertain) = self.parts();
        decision::basis_priority(gross.is_some(), incremental.is_some(), uncertain.is_some())
    }
}

impl Recommendation<'_> {
    fn basis(self) -> EstimateBasis {
        match self.estimate {
            Estimate::Gross(_) => EstimateBasis::Gross,
            Estimate::Incremental(_) => EstimateBasis::Incremental,
            Estimate::Uncertain(_) => EstimateBasis::Uncertain,
            Estimate::Breakdown { .. } => EstimateBasis::Mixed,
        }
    }
    fn measured(&self) -> Option<Money> {
        match self.estimate {
            Estimate::Uncertain(_) => None,
            Estimate::Gross(_) | Estimate::Incremental(_) | Estimate::Breakdown { .. } => {
                self.verified
            }
        }
    }

    fn comparable(&self) -> i128 {
        let amount = match self.measured() {
            Some(measured) => measured,
            None => self.estimate.amount(),
        };
        amount.scaled_units()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceScope<'a> {
    pub resource: &'a ResourceKey,
    pub outcome: ScopeOutcome,
    pub source_evidence: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerifiedTotal {
    Complete(Money),
    Incomplete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CandidateDisposition {
    Selected,
    Suppressed(SuppressionReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuppressionReason {
    LessVerified,
    Ineligible,
    LowerAmount,
    LowerBasisRank,
    TieBreak,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlternativeEvidence {
    pub alternative_group: String,
    pub interval_start_ms: i64,
    pub interval_end_ms: i64,
    pub source_evidence: String,
    pub estimate: Estimate,
    pub verified: Option<Money>,
    pub eligible: bool,
    pub disposition: CandidateDisposition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeduplicatedAmount {
    estimate_basis: EstimateBasis,
    pub resource: ResourceKey,
    pub component: String,
    pub interval_start_ms: i64,
    pub interval_end_ms: i64,
    pub verified_interval: Option<(i64, i64)>,
    pub amount: Money,
    pub gross: Option<Money>,
    pub incremental: Option<Money>,
    pub uncertain: Option<Money>,
    pub verified: VerifiedTotal,
    pub eligible: bool,
    pub source_evidence: Box<[String]>,
    pub alternatives: Box<[AlternativeEvidence]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeEvidence {
    pub resource: ResourceKey,
    pub outcome: ScopeOutcome,
    pub source_evidence: Box<[String]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownScope {
    pub resource: ResourceKey,
    pub outcome: ScopeOutcome,
    pub source_evidence: Box<[String]>,
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Assessment {
        amounts: Box<[DeduplicatedAmount]>,
        scopes: Box<[ScopeEvidence]> => borrow &[ScopeEvidence],
        unknown_scopes: Box<[UnknownScope]> => borrow &[UnknownScope],
    }
}

fn estimate_kind(amount: &DeduplicatedAmount) -> EstimateBasis {
    amount.estimate_basis
}

fn verified_amount_basis(amount: &DeduplicatedAmount) -> Option<&Money> {
    match &amount.verified {
        VerifiedTotal::Complete(value) => Some(value),
        VerifiedTotal::Incomplete => None,
    }
}

#[derive(Default)]
struct VerifiedAccumulator {
    total: AmountAccumulator,
    seen: bool,
    incomplete: bool,
}

impl VerifiedAccumulator {
    fn add(&mut self, amount: Option<&Money>) -> Result<(), AssessmentError> {
        self.seen = true;
        if amount.is_none() {
            self.incomplete = true;
        }
        self.total.add(amount)
    }

    fn finish(self) -> Result<Option<VerifiedTotal>, AssessmentError> {
        if !self.seen {
            return Ok(None);
        }
        if self.incomplete {
            return Ok(Some(VerifiedTotal::Incomplete));
        }
        let amount = self.total.finish()?.ok_or(AssessmentError::Overflow)?;
        Ok(Some(VerifiedTotal::Complete(amount)))
    }
}

impl Assessment {
    #[must_use]
    pub fn amounts(&self) -> &[DeduplicatedAmount] {
        &self.amounts
    }

    pub fn checked_total(&self) -> Result<Option<Money>, AssessmentError> {
        let Some((first, rest)) = self.amounts.split_first() else {
            return Ok(None);
        };
        let basis = estimate_kind(first);
        if basis == EstimateBasis::Mixed {
            return Err(AssessmentError::MixedBasis);
        }
        let currency = first.amount.currency();
        let sum = checked_amount_total(first, rest, basis, currency)?;
        Ok(Some(Money::new(sum, currency)))
    }

    pub fn checked_basis_totals(&self) -> Result<BasisTotals, AssessmentError> {
        let mut totals = BasisAccumulators::default();
        for item in self.amounts.iter() {
            totals.add(item)?;
        }
        totals.finish()
    }
    #[must_use]
    pub fn estimate_basis(&self) -> EstimateBasis {
        let Some((first, rest)) = self.amounts.split_first() else {
            return EstimateBasis::Mixed;
        };
        let basis = estimate_kind(first);
        for amount in rest {
            if estimate_kind(amount) != basis {
                return EstimateBasis::Mixed;
            }
        }
        basis
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstimateBasis {
    Gross,
    Incremental,
    Uncertain,
    Mixed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BasisTotals {
    pub gross: Option<Money>,
    pub incremental: Option<Money>,
    pub uncertain: Option<Money>,
    pub verified_gross: Option<VerifiedTotal>,
    pub verified_incremental: Option<VerifiedTotal>,
    pub verified_uncertain: Option<VerifiedTotal>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum AssessmentError {
    #[error("recommendation count exceeds the bounded limit")]
    TooManyRecommendations,
    #[error("resource scope count exceeds the bounded limit")]
    TooManyScopes,
    #[error("output identity data exceeds the bounded limit")]
    OutputTooLarge,
    #[error("identity or evidence source is empty or exceeds its byte limit")]
    InvalidIdentity,
    #[error("recommendation interval is invalid")]
    InvalidInterval,
    #[error("component intervals overlap and cannot be safely added")]
    OverlappingIntervals,
    #[error("resource identity is associated with conflicting scope outcomes")]
    ConflictingScope,
    #[error("combined recommendation amount exceeds the supported range")]
    Overflow,
    #[error("recommendation amounts use different currencies")]
    MixedCurrency,
    #[error("recommendation amounts use different estimate bases")]
    MixedBasis,
}

#[derive(Default)]
struct BasisAccumulators {
    gross: AmountAccumulator,
    incremental: AmountAccumulator,
    uncertain: AmountAccumulator,
    verified_gross: VerifiedAccumulator,
    verified_incremental: VerifiedAccumulator,
    verified_uncertain: VerifiedAccumulator,
}

impl BasisAccumulators {
    fn add(&mut self, item: &DeduplicatedAmount) -> Result<(), AssessmentError> {
        self.gross.add(item.gross.as_ref())?;
        self.incremental.add(item.incremental.as_ref())?;
        self.uncertain.add(item.uncertain.as_ref())?;
        let verified = match estimate_kind(item) {
            EstimateBasis::Gross => (verified_amount_basis(item), None),
            EstimateBasis::Incremental | EstimateBasis::Mixed => {
                (None, verified_amount_basis(item))
            }
            EstimateBasis::Uncertain => (None, None),
        };
        if item.gross.is_some() {
            self.verified_gross.add(verified.0)?;
        }
        if item.incremental.is_some() {
            self.verified_incremental.add(verified.1)?;
        }
        if item.uncertain.is_some() {
            self.verified_uncertain.add(None)?;
        }
        Ok(())
    }

    fn finish(self) -> Result<BasisTotals, AssessmentError> {
        Ok(BasisTotals {
            gross: self.gross.finish()?,
            incremental: self.incremental.finish()?,
            uncertain: self.uncertain.finish()?,
            verified_gross: self.verified_gross.finish()?,
            verified_incremental: self.verified_incremental.finish()?,
            verified_uncertain: self.verified_uncertain.finish()?,
        })
    }
}

fn checked_amount_total(
    first: &DeduplicatedAmount,
    rest: &[DeduplicatedAmount],
    basis: EstimateBasis,
    currency: crate::prices::p01::Currency,
) -> Result<i128, AssessmentError> {
    let mut sum = decision::ExactTotal::default();
    sum.add(first.amount.scaled_units());
    for item in rest {
        if estimate_kind(item) != basis {
            return Err(AssessmentError::MixedBasis);
        }
        let units = compatible_units(currency, item.amount.currency(), item.amount.scaled_units())?;
        sum.add(units);
    }
    sum.finish().ok_or(AssessmentError::Overflow)
}

fn compatible_units(
    expected: crate::prices::p01::Currency,
    actual: crate::prices::p01::Currency,
    units: i128,
) -> Result<i128, AssessmentError> {
    decision::addend(expected.code(), actual.code(), units)
        .map_err(|_| AssessmentError::MixedCurrency)
}

#[derive(Default)]
struct AmountAccumulator {
    currency: Option<crate::prices::p01::Currency>,
    total: decision::ExactTotal,
}

impl AmountAccumulator {
    fn add(&mut self, amount: Option<&Money>) -> Result<(), AssessmentError> {
        let Some(present_amount) = amount else {
            return Ok(());
        };
        let currency = present_amount.currency();
        let units = match self.currency {
            Some(current) => compatible_units(current, currency, present_amount.scaled_units())?,
            None => {
                self.currency = Some(currency);
                present_amount.scaled_units()
            }
        };
        self.total.add(units);
        Ok(())
    }

    fn finish(self) -> Result<Option<Money>, AssessmentError> {
        let Self { currency, total } = self;
        currency
            .map(|item_currency| {
                total
                    .finish()
                    .map(|units| Money::new(units, item_currency))
                    .ok_or(AssessmentError::Overflow)
            })
            .transpose()
    }
}

struct ScopeRecord<'a> {
    outcome: ScopeOutcome,
    source_evidence: BTreeSet<&'a str>,
}

impl ScopeRecord<'_> {
    fn owned_sources(&self) -> Box<[String]> {
        self.source_evidence
            .iter()
            .copied()
            .map(String::from)
            .collect::<Vec<_>>()
            .into_boxed_slice()
    }
}

fn ordered_recommendations<'a, 'r>(
    recommendations: &'r [Recommendation<'a>],
) -> Result<Vec<&'r Recommendation<'a>>, AssessmentError> {
    let mut ordered = Vec::with_capacity(recommendations.len());
    for item in recommendations {
        validate_recommendation(item)?;
        ordered.push(item);
    }
    ordered.sort_unstable_by_key(|r| {
        (
            r.resource,
            r.component,
            r.interval_start_ms,
            r.interval_end_ms,
            r.alternative_group,
            evidence_order(r),
        )
    });
    ordered.dedup();
    Ok(ordered)
}

fn overlapping_group(
    first: &Recommendation<'_>,
    rest: &[&Recommendation<'_>],
) -> Result<(i64, usize), AssessmentError> {
    let mut end = first.interval_end_ms;
    let mut count = 1usize;
    for next in rest {
        if next.resource != first.resource || next.component != first.component {
            break;
        }
        let Some(merged) = decision::merge_overlapping_intervals(
            end,
            next.interval_start_ms,
            next.interval_end_ms,
        ) else {
            break;
        };
        if next.alternative_group != first.alternative_group {
            return Err(AssessmentError::OverlappingIntervals);
        }
        end = merged;
        count = count.saturating_add(1);
    }
    Ok((end, count))
}

pub fn deduplicate(
    recommendations: &[Recommendation<'_>],
    scopes: &[ResourceScope<'_>],
) -> Result<Assessment, AssessmentError> {
    if recommendations.len() > MAX_RECOMMENDATIONS {
        return Err(AssessmentError::TooManyRecommendations);
    }
    if scopes.len() > MAX_SCOPES {
        return Err(AssessmentError::TooManyScopes);
    }
    let mut ordered = ordered_recommendations(recommendations)?;
    let mut scope_map = collect_scopes(scopes)?;
    for recommendation in recommendations {
        scope_map
            .entry(recommendation.resource)
            .or_insert_with(|| ScopeRecord {
                outcome: ScopeOutcome::Unobserved,
                source_evidence: BTreeSet::new(),
            });
    }

    let mut remaining = scope_budget(&scope_map)?;
    let mut amounts = Vec::new();
    let mut pending = ordered.as_mut_slice();
    while let Some((&first, rest)) = pending.split_first() {
        let (end, count) = overlapping_group(first, rest)?;
        let (group, tail) = pending
            .split_at_mut_checked(count)
            .ok_or(AssessmentError::InvalidInterval)?;
        let complete = scope_map
            .get(first.resource)
            .is_some_and(|scope| scope.outcome == ScopeOutcome::Complete);
        group.sort_unstable_by_key(|r| evidence_order(r));
        amounts.push(emit_group(first, end, group, complete, &mut remaining)?);
        pending = tail;
    }
    let (next_scopes, unknown_scopes) = scope_outputs(scope_map);
    Ok(Assessment {
        amounts: amounts.into_boxed_slice(),
        scopes: next_scopes,
        unknown_scopes,
    })
}

fn scope_outputs(
    scope_map: BTreeMap<&ResourceKey, ScopeRecord<'_>>,
) -> (Box<[ScopeEvidence]>, Box<[UnknownScope]>) {
    let next_scopes = scope_map
        .iter()
        .map(|(resource, scope)| ScopeEvidence {
            resource: (*resource).clone(),
            outcome: scope.outcome,
            source_evidence: scope.owned_sources(),
        })
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let unknown_scopes = scope_map
        .into_iter()
        .filter(|(_, scope)| scope.outcome != ScopeOutcome::Complete)
        .map(|(resource, scope)| UnknownScope {
            source_evidence: scope.owned_sources(),
            resource: resource.clone(),
            outcome: scope.outcome,
        })
        .collect::<Vec<_>>()
        .into_boxed_slice();
    (next_scopes, unknown_scopes)
}

fn validate_recommendation(value: &Recommendation<'_>) -> Result<(), AssessmentError> {
    if value.component.is_empty()
        || value.component.len() > MAX_IDENTITY_BYTES
        || value.alternative_group.is_empty()
        || value.alternative_group.len() > MAX_IDENTITY_BYTES
        || value.source_evidence.is_empty()
        || value.source_evidence.len() > MAX_IDENTITY_BYTES
    {
        return Err(AssessmentError::InvalidIdentity);
    }
    if !decision::valid_interval(value.interval_start_ms, value.interval_end_ms) {
        return Err(AssessmentError::InvalidInterval);
    }
    let currency = value.estimate.amount().currency();
    let (gross, incremental, uncertain) = value.estimate.parts();
    if [gross, incremental, uncertain, value.verified]
        .into_iter()
        .flatten()
        .any(|money| money.currency() != currency)
    {
        return Err(AssessmentError::MixedCurrency);
    }
    Ok(())
}

fn validate_scope(value: &ResourceScope<'_>) -> Result<(), AssessmentError> {
    if value.source_evidence.is_empty() || value.source_evidence.len() > MAX_IDENTITY_BYTES {
        return Err(AssessmentError::InvalidIdentity);
    }
    Ok(())
}

fn evidence_order<'a>(r: &Recommendation<'a>) -> impl Ord + use<'a> {
    let (gross, incremental, uncertain) = r.estimate.parts();
    (
        r.source_evidence,
        r.interval_start_ms,
        r.interval_end_ms,
        r.estimate.amount().currency().code(),
        gross.map(Money::scaled_units),
        incremental.map(Money::scaled_units),
        uncertain.map(Money::scaled_units),
        r.verified.map(Money::scaled_units),
        r.eligible,
    )
}

fn rank(index: usize, candidate: &Recommendation<'_>) -> decision::Rank {
    let measured = candidate.measured();
    decision::project_rank(
        index,
        &decision::RankInput {
            currency: candidate.estimate.amount().currency().code(),
            verified: measured.is_some(),
            eligible: candidate.eligible,
            basis: candidate.estimate.priority(),
        },
        &decision::RankAmounts {
            measured: measured.map_or(0, Money::scaled_units),
            estimate: candidate.estimate.amount().scaled_units(),
        },
    )
}

fn reduce_rank_group(group: &[&Recommendation<'_>]) -> Result<decision::Rank, AssessmentError> {
    let first = group.first().ok_or(AssessmentError::InvalidIdentity)?;
    let currency = first.estimate.amount().currency().code();
    let mut candidates = group.iter().enumerate();
    let (index, candidate) = candidates.next().ok_or(AssessmentError::InvalidIdentity)?;
    let mut winner = rank(index, candidate);
    for (current_index, current_candidate) in candidates {
        let current = rank(current_index, current_candidate);
        winner = decision::reduce_group(&currency, &winner, &current)
            .map_err(|_| AssessmentError::MixedCurrency)?;
    }
    Ok(winner)
}

fn emit_group(
    first: &Recommendation<'_>,
    end: i64,
    group: &[&Recommendation<'_>],
    complete: bool,
    remaining: &mut usize,
) -> Result<DeduplicatedAmount, AssessmentError> {
    let winner = reduce_rank_group(group)?;
    let result = decision::contribution(&winner, complete);
    let selected = group
        .get(result.winner.index)
        .ok_or(AssessmentError::InvalidIdentity)?;
    let amount = selected.estimate.amount();
    let estimate_basis = selected.basis();
    let (gross, incremental, uncertain) = selected.estimate.parts();
    let fixed = resource_identity_bytes(first.resource)
        .and_then(|n| n.checked_add(first.component.len()))
        .ok_or(AssessmentError::OutputTooLarge)?;
    *remaining = remaining
        .checked_sub(fixed)
        .ok_or(AssessmentError::OutputTooLarge)?;
    let (sources, alternatives) =
        group_alternatives(group, selected, result.winner.index, remaining)?;
    let verified = result
        .verified
        .map(|units| Money::new(units, amount.currency()))
        .map_or(VerifiedTotal::Incomplete, VerifiedTotal::Complete);
    let verified_interval = decision::selected_verified_interval(
        selected.interval_start_ms,
        selected.interval_end_ms,
        matches!(&verified, VerifiedTotal::Complete(_)),
    );
    Ok(DeduplicatedAmount {
        resource: first.resource.clone(),
        component: first.component.to_owned(),
        interval_start_ms: first.interval_start_ms,
        interval_end_ms: end,
        verified_interval,
        estimate_basis,
        amount,
        gross,
        incremental,
        uncertain,
        verified,
        eligible: result.winner.eligible,
        source_evidence: sources,
        alternatives,
    })
}

type GroupEvidence = (Box<[String]>, Box<[AlternativeEvidence]>);

fn group_alternatives(
    group: &[&Recommendation<'_>],
    selected: &Recommendation<'_>,
    winner_index: usize,
    remaining: &mut usize,
) -> Result<GroupEvidence, AssessmentError> {
    let mut sources = Vec::new();
    let mut alternatives = Vec::with_capacity(group.len());
    let mut prior = None;
    for (index, candidate) in group.iter().enumerate() {
        let source = candidate.source_evidence;
        let distinct = prior != Some(source);
        *remaining = remaining
            .checked_sub(candidate.alternative_group.len())
            .and_then(|n| n.checked_sub(source.len()))
            .and_then(|n| n.checked_sub(if distinct { source.len() } else { 0 }))
            .ok_or(AssessmentError::OutputTooLarge)?;
        if distinct {
            sources.push(source.to_owned());
            prior = Some(source);
        }
        alternatives.push(AlternativeEvidence {
            alternative_group: candidate.alternative_group.to_owned(),
            interval_start_ms: candidate.interval_start_ms,
            interval_end_ms: candidate.interval_end_ms,
            source_evidence: source.to_owned(),
            estimate: candidate.estimate,
            verified: candidate.verified,
            eligible: candidate.eligible,
            disposition: if index == winner_index {
                CandidateDisposition::Selected
            } else {
                CandidateDisposition::Suppressed(suppression_reason(candidate, selected))
            },
        });
    }
    Ok((sources.into_boxed_slice(), alternatives.into_boxed_slice()))
}

fn suppression_reason(
    candidate: &Recommendation<'_>,
    selected: &Recommendation<'_>,
) -> SuppressionReason {
    if candidate.measured().is_none() && selected.measured().is_some() {
        return SuppressionReason::LessVerified;
    }
    if !candidate.eligible && selected.eligible {
        return SuppressionReason::Ineligible;
    }
    if candidate.comparable() < selected.comparable() {
        return SuppressionReason::LowerAmount;
    }
    if candidate.estimate.priority() < selected.estimate.priority() {
        return SuppressionReason::LowerBasisRank;
    }
    SuppressionReason::TieBreak
}

fn collect_scopes<'a>(
    scopes: &[ResourceScope<'a>],
) -> Result<BTreeMap<&'a ResourceKey, ScopeRecord<'a>>, AssessmentError> {
    let mut collected = BTreeMap::new();
    for scope in scopes {
        validate_scope(scope)?;
        let record = collected
            .entry(scope.resource)
            .or_insert_with(|| ScopeRecord {
                outcome: scope.outcome,
                source_evidence: BTreeSet::new(),
            });
        if record.outcome != scope.outcome {
            return Err(AssessmentError::ConflictingScope);
        }
        record.source_evidence.insert(scope.source_evidence);
    }
    Ok(collected)
}

fn scope_budget(
    scopes: &BTreeMap<&ResourceKey, ScopeRecord<'_>>,
) -> Result<usize, AssessmentError> {
    scopes
        .iter()
        .try_fold(MAX_OUTPUT_IDENTITY_BYTES, |remaining, (resource, scope)| {
            let size = resource_identity_bytes(resource)
                .and_then(|fixed| {
                    scope
                        .source_evidence
                        .iter()
                        .try_fold(fixed, |bytes, source| bytes.checked_add(source.len()))
                })
                .ok_or(AssessmentError::OutputTooLarge)?;
            let copies = if scope.outcome == ScopeOutcome::Complete {
                1
            } else {
                2
            };
            size.checked_mul(copies)
                .and_then(|bytes| remaining.checked_sub(bytes))
                .ok_or(AssessmentError::OutputTooLarge)
        })
}

fn resource_identity_bytes(resource: &ResourceKey) -> Option<usize> {
    resource
        .account
        .as_str()
        .len()
        .checked_add(resource.region.as_str().len())?
        .checked_add(resource.kind.as_str().len())?
        .checked_add(resource.id.as_str().len())
}

#[cfg(kani)]
mod kani_proofs {
    use super::{
        AssessmentError, BasisTotals, CandidateDisposition, Estimate, Recommendation,
        ResourceScope, VerifiedTotal, deduplicate,
    };
    use crate::prices::p01::{Currency, Money};
    use inventory_core::inventory::{
        AccountId, Kind, Region, ResourceId, ResourceKey, ScopeOutcome,
    };

    #[kani::proof]
    #[kani::unwind(64)]
    fn production_deduplicate_selects_compatible_overlap_once_and_adds_components() {
        let account = match AccountId::parse("123456789012") {
            Ok(value) => value,
            Err(_) => panic!("fixed Kani account fixture is invalid"),
        };
        let region = match Region::parse("us-east-1") {
            Ok(value) => value,
            Err(_) => panic!("fixed Kani region fixture is invalid"),
        };
        let kind = match Kind::parse("aws::ec2::instance") {
            Ok(value) => value,
            Err(_) => panic!("fixed Kani kind fixture is invalid"),
        };
        let id = match ResourceId::parse("i-0abc123") {
            Ok(value) => value,
            Err(_) => panic!("fixed Kani resource fixture is invalid"),
        };
        let resource = ResourceKey {
            account,
            region,
            kind,
            id,
        };
        let scopes = [ResourceScope {
            resource: &resource,
            outcome: ScopeOutcome::Complete,
            source_evidence: "scope",
        }];
        let left: i8 = kani::any();
        let right: i8 = kani::any();
        let base = Recommendation {
            resource: &resource,
            component: "compute",
            interval_start_ms: 10,
            interval_end_ms: 20,
            alternative_group: "choice",
            estimate: Estimate::Incremental(Money::new(i128::from(left), Currency::USD)),
            verified: Some(Money::new(i128::from(left), Currency::USD)),
            eligible: true,
            source_evidence: "left",
        };
        let recommendations = [
            base,
            Recommendation {
                interval_start_ms: 15,
                interval_end_ms: 25,
                estimate: Estimate::Incremental(Money::new(i128::from(right), Currency::USD)),
                verified: Some(Money::new(i128::from(right), Currency::USD)),
                source_evidence: "right",
                ..base
            },
            Recommendation {
                component: "license",
                alternative_group: "license-choice",
                estimate: Estimate::Gross(Money::new(7, Currency::USD)),
                verified: Some(Money::new(7, Currency::USD)),
                source_evidence: "license",
                ..base
            },
        ];
        let result = deduplicate(&recommendations, &scopes);
        let assessment = match result {
            Ok(assessment) => assessment,
            Err(error) => panic!("valid production fixture was rejected: {error}"),
        };
        assert_eq!(assessment.amounts().len(), 2);
        assert_eq!(
            assessment.amounts()[0].amount.scaled_units(),
            i128::from(left.max(right))
        );
        assert_eq!(assessment.checked_total(), Err(AssessmentError::MixedBasis));
        kani::cover!(
            assessment.checked_total() == Err(AssessmentError::MixedBasis),
            "unqualified total rejects mixed estimate bases"
        );
        assert_eq!(assessment.amounts()[0].interval_start_ms, 10);
        assert_eq!(assessment.amounts()[0].interval_end_ms, 25);
        assert_eq!(
            assessment.amounts()[0].verified_interval,
            Some(if left >= right { (10, 20) } else { (15, 25) })
        );
        assert_eq!(assessment.amounts()[0].alternatives.len(), 2);
        if left > right {
            assert!(matches!(
                assessment.amounts()[0].alternatives[0].disposition,
                CandidateDisposition::Selected
            ));
        } else if right > left {
            assert!(matches!(
                assessment.amounts()[0].alternatives[1].disposition,
                CandidateDisposition::Selected
            ));
        } else {
            assert!(matches!(
                assessment.amounts()[0].alternatives[0].disposition,
                CandidateDisposition::Selected
            ));
            kani::cover!(
                left == 10 && right == 10,
                "source identity breaks equal-value tie"
            );
        }
        assert_eq!(
            assessment.amounts()[0].verified,
            VerifiedTotal::Complete(Money::new(i128::from(left.max(right)), Currency::USD))
        );
        let partial_alternative = [
            recommendations[0],
            Recommendation {
                verified: None,
                ..recommendations[1]
            },
        ];
        let partial_result = deduplicate(&partial_alternative, &scopes);
        let partial_result = match partial_result {
            Ok(assessment) => assessment,
            Err(error) => panic!("partial overlapping candidate was rejected: {error}"),
        };
        assert!(matches!(
            partial_result.amounts(),
            [item] if item.interval_start_ms == 10
                && item.interval_end_ms == 25
                && item.verified_interval == Some((10, 20))
                && item.verified
                    == VerifiedTotal::Complete(Money::new(i128::from(left), Currency::USD))
                && partial_result.estimate_basis() == super::EstimateBasis::Incremental
        ));
        let measured_wins = [
            Recommendation {
                estimate: Estimate::Incremental(Money::new(200, Currency::USD)),
                verified: Some(Money::new(10, Currency::USD)),
                ..recommendations[0]
            },
            Recommendation {
                estimate: Estimate::Incremental(Money::new(100, Currency::USD)),
                verified: Some(Money::new(20, Currency::USD)),
                ..recommendations[1]
            },
        ];
        let measured_result = deduplicate(&measured_wins, &scopes);
        let measured_result = match measured_result {
            Ok(assessment) => assessment,
            Err(error) => panic!("valid measured alternatives were rejected: {error}"),
        };
        assert!(matches!(
            measured_result.amounts(),
            [item] if item.amount == Money::new(100, Currency::USD)
                && item.verified_interval == Some((15, 25))
                && item.verified == VerifiedTotal::Complete(Money::new(20, Currency::USD))
                && item.alternatives[1].disposition == CandidateDisposition::Selected
        ));
        let breakdown_wins = [
            Recommendation {
                estimate: Estimate::Breakdown {
                    gross: Money::new(30, Currency::USD),
                    incremental: Money::new(i128::from(left), Currency::USD),
                    uncertain: Money::new(2, Currency::USD),
                },
                source_evidence: "breakdown",
                ..recommendations[0]
            },
            recommendations[0],
        ];
        let breakdown_result = deduplicate(&breakdown_wins, &scopes);
        assert!(matches!(
            &breakdown_result,
            Ok(report) if report.amounts()[0].amount == Money::new(i128::from(left), Currency::USD)
                && report.amounts()[0].gross == Some(Money::new(30, Currency::USD))
                && report.amounts()[0].incremental == Some(Money::new(i128::from(left), Currency::USD))
                && report.amounts()[0].uncertain == Some(Money::new(2, Currency::USD))
                && report.amounts()[0].alternatives[0].disposition == CandidateDisposition::Selected
        ));
        let breakdown_totals = match &breakdown_result {
            Ok(report) => report.checked_basis_totals(),
            Err(error) => Err(*error),
        };
        assert_eq!(
            breakdown_totals,
            Ok(BasisTotals {
                gross: Some(Money::new(30, Currency::USD)),
                incremental: Some(Money::new(i128::from(left), Currency::USD)),
                uncertain: Some(Money::new(2, Currency::USD)),
                verified_gross: Some(VerifiedTotal::Incomplete),
                verified_incremental: Some(VerifiedTotal::Complete(Money::new(
                    i128::from(left),
                    Currency::USD
                ))),
                verified_uncertain: Some(VerifiedTotal::Incomplete),
            })
        );
        let mixed_basis = [
            recommendations[0],
            Recommendation {
                component: "license",
                alternative_group: "license-choice",
                estimate: Estimate::Gross(Money::new(7, Currency::USD)),
                verified: Some(Money::new(7, Currency::USD)),
                source_evidence: "license",
                ..recommendations[1]
            },
        ];
        let mixed_basis = match deduplicate(&mixed_basis, &scopes) {
            Ok(assessment) => assessment,
            Err(error) => panic!("mixed-basis alternatives were rejected early: {error}"),
        };
        assert_eq!(mixed_basis.estimate_basis(), super::EstimateBasis::Mixed);
        assert_eq!(
            mixed_basis.checked_total(),
            Err(AssessmentError::MixedBasis)
        );
        kani::cover!(left == 10 && right == 20, "first alternative is suppressed");
        kani::cover!(
            left == 20 && right == 10,
            "second alternative is suppressed"
        );
        kani::cover!(
            left == 10 && right == 9,
            "independent component adds to selected alternative"
        );

        let adjacent = [
            recommendations[0],
            Recommendation {
                interval_start_ms: 20,
                interval_end_ms: 30,
                ..recommendations[1]
            },
        ];
        let adjacent_result = deduplicate(&adjacent, &scopes);
        assert!(
            matches!(&adjacent_result, Ok(report) if matches!(report.amounts(), [first, second]
            if first.amount == Money::new(i128::from(left), Currency::USD)
            && first.verified_interval == Some((10, 20))
            && second.amount == Money::new(i128::from(right), Currency::USD)
            && second.verified_interval == Some((20, 30))))
        );
        assert_eq!(
            adjacent_result.and_then(|report| report.checked_total()),
            Ok(Some(Money::new(
                i128::from(left) + i128::from(right),
                Currency::USD
            )))
        );
        kani::cover!(
            left == 10 && right == 20,
            "adjacent windows remain separate"
        );

        let eligible_wins = [
            recommendations[0],
            Recommendation {
                estimate: Estimate::Incremental(Money::new(100, Currency::USD)),
                verified: Some(Money::new(100, Currency::USD)),
                eligible: false,
                source_evidence: "default",
                ..recommendations[1]
            },
        ];
        assert_eq!(
            deduplicate(&eligible_wins, &scopes).map(|report| report.amounts()[0].amount),
            Ok(Money::new(i128::from(left), Currency::USD))
        );
        let eligible_result = deduplicate(&eligible_wins, &scopes);
        assert!(matches!(
            &eligible_result,
            Ok(report) if matches!(
                report.amounts()[0].alternatives.as_ref(),
                [default, selected]
                    if report.amounts()[0].amount == Money::new(i128::from(left), Currency::USD)
                        && report.amounts()[0].verified_interval == Some((10, 20))
                        && report.amounts()[0].eligible
                        && default.source_evidence == "default"
                        && default.disposition == CandidateDisposition::Suppressed(
                            super::SuppressionReason::Ineligible
                        )
                        && selected.source_evidence == "left"
                        && selected.disposition == CandidateDisposition::Selected
            )
        ));
        kani::cover!(
            left == 10 && right == 20,
            "eligible candidate outranks higher-valued default"
        );

        let invalid_component_currency = [
            recommendations[0],
            Recommendation {
                component: "license",
                alternative_group: "license-choice",
                estimate: Estimate::Gross(Money::new(7, Currency::EUR)),
                verified: Some(Money::new(7, Currency::EUR)),
                source_evidence: "license",
                ..recommendations[1]
            },
        ];
        assert_eq!(
            deduplicate(&invalid_component_currency, &scopes),
            Err(AssessmentError::MixedCurrency)
        );

        let invalid = [Recommendation {
            interval_start_ms: 20,
            interval_end_ms: 20,
            ..recommendations[0]
        }];
        assert_eq!(
            deduplicate(&invalid, &scopes),
            Err(AssessmentError::InvalidInterval)
        );
        assert!(deduplicate(&recommendations, &scopes).is_ok());
        kani::cover!(
            left == 10 && right == 20,
            "invalid interval rejection is reachable"
        );

        let invalid_total_basis = [
            recommendations[0],
            Recommendation {
                component: "license",
                alternative_group: "license-choice",
                estimate: Estimate::Gross(Money::new(7, Currency::USD)),
                verified: Some(Money::new(7, Currency::USD)),
                source_evidence: "license",
                ..recommendations[1]
            },
        ];
        let invalid_total = match deduplicate(&invalid_total_basis, &scopes) {
            Ok(assessment) => assessment,
            Err(error) => panic!("mixed-basis fixture was rejected: {error}"),
        };
        assert_eq!(
            invalid_total.checked_total(),
            Err(AssessmentError::MixedBasis)
        );
        assert_eq!(invalid_total.estimate_basis(), super::EstimateBasis::Mixed);
        assert_eq!(
            invalid_total.checked_basis_totals(),
            Ok(BasisTotals {
                gross: Some(Money::new(7, Currency::USD)),
                incremental: Some(Money::new(i128::from(left), Currency::USD)),
                uncertain: None,
                verified_gross: Some(VerifiedTotal::Complete(Money::new(7, Currency::USD))),
                verified_incremental: Some(VerifiedTotal::Complete(Money::new(
                    i128::from(left),
                    Currency::USD
                ))),
                verified_uncertain: None,
            })
        );

        let independent_mixed = [
            recommendations[0],
            Recommendation {
                component: "license",
                alternative_group: "license-choice",
                estimate: Estimate::Incremental(Money::new(7, Currency::EUR)),
                verified: Some(Money::new(7, Currency::EUR)),
                source_evidence: "license",
                ..recommendations[1]
            },
        ];
        let independent = match deduplicate(&independent_mixed, &scopes) {
            Ok(assessment) => assessment,
            Err(error) => {
                panic!("independent mixed-currency components were rejected early: {error}")
            }
        };
        assert_eq!(independent.amounts().len(), 2);
        assert_eq!(
            independent.amounts()[0].amount,
            Money::new(i128::from(left), Currency::USD)
        );
        assert_eq!(
            independent.amounts()[1].amount,
            Money::new(7, Currency::EUR)
        );
        assert_eq!(
            independent.checked_total(),
            Err(AssessmentError::MixedCurrency)
        );
        let partly_verified = [
            recommendations[0],
            Recommendation {
                component: "license",
                alternative_group: "license-choice",
                estimate: Estimate::Incremental(Money::new(7, Currency::USD)),
                verified: None,
                source_evidence: "unverified-license",
                ..recommendations[1]
            },
        ];
        let partly_verified = match deduplicate(&partly_verified, &scopes) {
            Ok(assessment) => assessment,
            Err(error) => panic!("partly verified independent components were rejected: {error}"),
        };
        assert_eq!(
            partly_verified.checked_basis_totals(),
            Ok(BasisTotals {
                gross: None,
                incremental: Some(Money::new(i128::from(left) + 7, Currency::USD)),
                uncertain: None,
                verified_gross: None,
                verified_incremental: Some(VerifiedTotal::Incomplete),
                verified_uncertain: None,
            })
        );
        assert_eq!(
            independent.checked_basis_totals(),
            Err(AssessmentError::MixedCurrency)
        );
        kani::cover!(
            left == 10 && right == 20,
            "independent currencies rejected by aggregate total"
        );

        assert_eq!(
            mixed_basis.checked_total(),
            Err(AssessmentError::MixedBasis)
        );

        let empty_amounts = match deduplicate(&[], &scopes) {
            Ok(assessment) => assessment,
            Err(error) => panic!("empty production fixture was rejected: {error}"),
        };
        assert_eq!(
            empty_amounts.checked_basis_totals(),
            Ok(BasisTotals {
                gross: None,
                incremental: None,
                uncertain: None,
                verified_gross: None,
                verified_incremental: None,
                verified_uncertain: None,
            })
        );
        assert_eq!(empty_amounts.checked_total(), Ok(None));

        let mixed = [
            recommendations[0],
            Recommendation {
                estimate: Estimate::Incremental(Money::new(7, Currency::EUR)),
                verified: Some(Money::new(7, Currency::EUR)),
                ..recommendations[1]
            },
        ];
        assert_eq!(
            deduplicate(&mixed, &scopes),
            Err(AssessmentError::MixedCurrency)
        );
        assert_eq!(
            deduplicate(&recommendations, &scopes),
            Ok(assessment.clone())
        );
        kani::cover!(
            left == 10 && right == 20,
            "mixed currency rejection is reachable"
        );
    }
}
