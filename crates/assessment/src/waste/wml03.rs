//! wml03 — ML waste checks: unattached notebook storage and expired training
//! artifact.
//!
//! Pure, deterministic, table-driven; no I/O. Pricing is joined only on proven
//! quantities: the resolved per-unit rate and the proven monthly billable
//! quantity (GiB-month for notebook block storage, byte-month for retained
//! training artifacts). Missing required evidence yields
//! [`Classification::NotAssessed`], never a zero or a savings claim. A hygiene
//! flag alone (unattached notebook, expired artifact) never produces a billing
//! claim without a proven quantity and resolved rate.
//!
//! Each check ID is isolated: a notebook instance only ever matches the
//! unattached-notebook-storage check, a training artifact only the
//! expired-training-artifact check, and only that ID's evidence and priced
//! component are emitted. Retention (idle age below the configured days)
//! blocks cleanup guidance for both IDs.
//!
//! Production-facing projection: `recommendations` joins each assessed result to
//! the real evidence `FindingView` for its full resource key, account, source,
//! stable identity and exact observation. It produces a
//! [`wml03::SavingsRecommendation`] carrying that bound evidence.
//! `current_recommendations` restricts the join to the current (non-historical)
//! sections of a view, so historical recommendations are never priced. Amounts
//! stay `None` unless the check
//! actually priced the subject with a proven quantity and resolved rate; the
//! existing report::csv::savings consumer gates them behind cost consent.

#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per ML waste signal.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// SageMaker notebook instance whose block storage AWS reports unattached.
    UnattachedNotebookStorage,
    /// Training artifact past its configured retention horizon.
    ExpiredTrainingArtifact,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnattachedNotebookStorage => "wml03.unattached_notebook_storage",
            CheckId::ExpiredTrainingArtifact => "wml03.expired_training_artifact",
        }
    }

    /// AWS source and billable unit described by the check.
    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::UnattachedNotebookStorage => {
                ("sagemaker:DescribeNotebookInstance+CloudWatch", "GiB-month")
            }
            CheckId::ExpiredTrainingArtifact => ("sagemaker:DescribeTrainingJob", "byte-month"),
        }
    }
}

/// Resource kinds this slice distinguishes.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    NotebookInstance,
    TrainingArtifact,
}

/// Proven per-subject evidence. Absent observations are never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MlEvidence {
    pub resource_kind: ResourceKind,
    /// Notebook state: true when AWS reports the instance's storage
    /// unattached (its volume no longer written by the notebook).
    pub unattached: bool,
    /// Whether an artifact-age observation interval was available.
    pub artifact_age_observed: bool,
    /// Observed artifact age in days (meaningful only when
    /// `artifact_age_observed`); a negative observation is invalid evidence. The
    /// artifact is expired only when this observed age reaches the policy's
    /// `artifact_retention_days` horizon.
    pub artifact_age_days: i128,
    /// True when AWS reports that the training job is still active; active jobs
    /// are counterexamples even when an old artifact-age signal is present.
    pub artifact_active: bool,
    /// Proven monthly billable quantity: GiB-month of unattached notebook
    /// block storage, or byte-month of retained training artifacts.
    pub quantity: i128,
    /// Proven age in days of the unattached state (notebook check). For a
    /// training artifact this is the proven billing-age of the retained
    /// bytes; artifact expiry is decided only by the separately observed
    /// artifact age in `artifact_age_days` against the artifact retention horizon.
    pub age_days: i128,
}

/// Policy knobs: monthly cost gates per check and the idle-age lookback.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MlPolicy {
    pub notebook_threshold: i128,
    pub artifact_threshold: i128,
    /// Minimum idle age in days before cleanup guidance applies.
    pub retention_days: i128,
    /// Minimum observed artifact age in days before a training artifact
    /// counts as expired. A negative horizon is invalid policy.
    pub artifact_retention_days: i128,
}

#[cfg(not(inventory_verus))]
impl MlPolicy {
    /// Conservative starting policy: monthly cost gates of 10 for unattached
    /// notebook storage and 24 for expired training artifacts, a 30-day idle
    /// lookback, and a 90-day artifact-expiry horizon.
    pub const fn default_policy() -> Self {
        Self {
            notebook_threshold: 10,
            artifact_threshold: 24,
            retention_days: 30,
            artifact_retention_days: 90,
        }
    }
}

/// Resolved rate for the evidence unit. `None` means unresolved — the subject
/// is not-assessed rather than priced at a guess. Notebook quantity is
/// monthly GiB and artifact quantity is monthly retained bytes, so each
/// product is a monthly cost rather than a hygiene-flag billing claim.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MlRates {
    pub rate_per_unit: Option<i128>,
}

#[cfg(any(test, kani))]
impl MlRates {
    /// Resolved rate fixture; test and proof builds only.
    pub const fn resolved(rate_per_unit: i128) -> Self {
        Self {
            rate_per_unit: Some(rate_per_unit),
        }
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidAge,
    InvalidRate,
    InvalidObservation,
    InvalidBinding,
    MissingRate,
    MissingObservation,
    InvalidPolicy,
    ArithmeticOverflow,
}

/// The outcome for one (check, subject) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
        if cost > 0 && cost >= threshold {
            Classification::Priced {
                monthly_savings: cost,
            }
        } else {
            Classification::BelowThreshold { monthly_cost: cost }
        }
    }

    pub open spec fn priced_gate_spec(
        ev: MlEvidence,
        policy: MlPolicy,
        rates: MlRates,
        threshold: i128,
    ) -> Classification {
        if ev.age_days < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidAge)
        } else if ev.quantity < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else if policy.retention_days < 0 || threshold < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else {
            match rates.rate_per_unit {
                None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                Some(rate) => {
                    if rate < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                    } else {
                        let product = ev.quantity as int * rate as int;
                        if product < i128::MIN as int || product > i128::MAX as int {
                            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                        } else if ev.age_days < policy.retention_days {
                            Classification::NotEligible
                        } else {
                            threshold_classification_spec(product as i128, threshold)
                        }
                    }
                }
            }
        }
    }

    pub open spec fn classify_notebook_spec(
        ev: MlEvidence,
        policy: MlPolicy,
        rates: MlRates,
    ) -> Classification {
        match ev.resource_kind {
            ResourceKind::NotebookInstance => {
                if !ev.unattached {
                    Classification::NotEligible
                } else {
                    priced_gate_spec(ev, policy, rates, policy.notebook_threshold)
                }
            }
            ResourceKind::TrainingArtifact => Classification::NotEligible,
        }
    }

    pub open spec fn classify_artifact_spec(
        ev: MlEvidence,
        policy: MlPolicy,
        rates: MlRates,
    ) -> Classification {
        match ev.resource_kind {
            ResourceKind::TrainingArtifact => {
                if !ev.artifact_age_observed {
                    Classification::NotAssessed(NotAssessedReason::MissingObservation)
                } else if ev.artifact_age_days < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                } else if policy.artifact_retention_days < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                } else if ev.artifact_active
                    || ev.artifact_age_days < policy.artifact_retention_days
                {
                    // Active jobs are counterexamples, and real observed age
                    // vs the expiry horizon gates expiry: an artifact younger
                    // than the horizon is not yet expired, so the hygiene flag
                    // alone never prices it.
                    Classification::NotEligible
                } else {
                    priced_gate_spec(ev, policy, rates, policy.artifact_threshold)
                }
            }
            ResourceKind::NotebookInstance => Classification::NotEligible,
        }
    }

    pub open spec fn classify_spec(
        check: CheckId,
        ev: MlEvidence,
        policy: MlPolicy,
        rates: MlRates,
    ) -> Classification {
        match check {
            CheckId::UnattachedNotebookStorage => classify_notebook_spec(ev, policy, rates),
            CheckId::ExpiredTrainingArtifact => classify_artifact_spec(ev, policy, rates),
        }
    }
}

/// Full resource and exact evidence identity bound to one assessment row.
/// `ResourceKey` equality includes account, region, kind and resource ID; the
/// assessment view separately validates the finding's account scope and source
/// link for that key.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

#[cfg(not(inventory_verus))]
impl MlBinding {
    fn matches_identity(&self, finding: &FindingView<'_>) -> bool {
        &self.resource == finding.resource()
            && self.resource.id.as_str().as_bytes() == finding.finding().subject_key()
            && self.source.as_bytes() == finding.finding().evidence_source()
            && self.stable_id == finding.stable_id()
    }

    fn matches_observation(&self, finding: &FindingView<'_>) -> bool {
        self.evidence_reference == finding.finding().selected_provenance().evidence_reference()
            && self.period == finding.finding().period()
    }
}

/// One bound subject/check input row.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlInput {
    pub binding: MlBinding,
    pub check: CheckId,
    pub evidence: MlEvidence,
}

/// One bound subject/check result carrying its evidence and outcome.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlResult {
    pub binding: MlBinding,
    pub check: CheckId,
    pub evidence: MlEvidence,
    pub classification: Classification,
}

/// Request consumed by the assessment boundary.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlRequest {
    pub inputs: Vec<MlInput>,
    pub rates: MlRates,
    pub policy: MlPolicy,
}

/// Published assessment boundary output.
///
/// Its state is private: consumers read it through accessors and must obtain it
/// from [`assess_ml`], so a projection cannot mint a priced result.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlAssessment {
    items: Vec<MlResult>,
    priced_total_monthly_savings: i128,
    /// Only priced results are published; unpriced reasons are never savings.
    publication: Vec<MlResult>,
}

#[cfg(not(inventory_verus))]
impl MlAssessment {
    /// All assessed subject/check results, including explicit unpriced reasons.
    pub fn items(&self) -> &[MlResult] {
        &self.items
    }

    /// Sum of the authentic priced components in this assessment.
    pub fn priced_total_monthly_savings(&self) -> i128 {
        self.priced_total_monthly_savings
    }

    /// Only the priced results eligible for publication.
    pub fn publication(&self) -> &[MlResult] {
        &self.publication
    }
}

/// Classify one subject against one check. Active counterexamples return
/// `NotEligible`; required evidence is validated before retention can block
/// cleanup, so an unobserved interval or unresolved rate remains `NotAssessed`.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, policy, rates),
))]
pub fn classify(
    check: CheckId,
    ev: MlEvidence,
    policy: MlPolicy,
    rates: MlRates,
) -> Classification {
    let result = match check {
        CheckId::UnattachedNotebookStorage => classify_notebook(ev, policy, rates),
        CheckId::ExpiredTrainingArtifact => classify_artifact(ev, policy, rates),
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_spec(check, ev, policy, rates)) by {
            reveal(classify_spec);
            reveal(classify_notebook_spec);
            reveal(classify_artifact_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_notebook_spec(ev, policy, rates),
))]
fn classify_notebook(ev: MlEvidence, policy: MlPolicy, rates: MlRates) -> Classification {
    match ev.resource_kind {
        ResourceKind::NotebookInstance => {
            if !ev.unattached {
                #[cfg(inventory_verus)]
                proof! {
                    assert(Classification::NotEligible == classify_notebook_spec(ev, policy, rates)) by {
                        reveal(classify_notebook_spec);
                    }
                }
                Classification::NotEligible
            } else {
                let result = priced_gate(ev, policy, rates, policy.notebook_threshold);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == classify_notebook_spec(ev, policy, rates)) by {
                        reveal(classify_notebook_spec);
                        reveal(priced_gate_spec);
                    }
                }
                result
            }
        }
        ResourceKind::TrainingArtifact => {
            #[cfg(inventory_verus)]
            proof! {
                assert(Classification::NotEligible == classify_notebook_spec(ev, policy, rates)) by {
                    reveal(classify_notebook_spec);
                }
            }
            Classification::NotEligible
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_artifact_spec(ev, policy, rates),
))]
fn classify_artifact(ev: MlEvidence, policy: MlPolicy, rates: MlRates) -> Classification {
    match ev.resource_kind {
        ResourceKind::TrainingArtifact => {
            if !ev.artifact_age_observed {
                #[cfg(inventory_verus)]
                proof! {
                    assert(Classification::NotAssessed(NotAssessedReason::MissingObservation)
                        == classify_artifact_spec(ev, policy, rates)) by {
                        reveal(classify_artifact_spec);
                    }
                }
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if ev.artifact_age_days < 0 {
                #[cfg(inventory_verus)]
                proof! {
                    assert(Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                        == classify_artifact_spec(ev, policy, rates)) by {
                        reveal(classify_artifact_spec);
                    }
                }
                Classification::NotAssessed(NotAssessedReason::InvalidObservation)
            } else if policy.artifact_retention_days < 0 {
                #[cfg(inventory_verus)]
                proof! {
                    assert(Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                        == classify_artifact_spec(ev, policy, rates)) by {
                        reveal(classify_artifact_spec);
                    }
                }
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else if ev.artifact_active
                || ev.artifact_age_days < policy.artifact_retention_days
            {
                #[cfg(inventory_verus)]
                proof! {
                    assert(Classification::NotEligible == classify_artifact_spec(ev, policy, rates)) by {
                        reveal(classify_artifact_spec);
                    }
                }
                Classification::NotEligible
            } else {
                let result = priced_gate(ev, policy, rates, policy.artifact_threshold);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == classify_artifact_spec(ev, policy, rates)) by {
                        reveal(classify_artifact_spec);
                        reveal(priced_gate_spec);
                    }
                }
                result
            }
        }
        ResourceKind::NotebookInstance => {
            #[cfg(inventory_verus)]
            proof! {
                assert(Classification::NotEligible == classify_artifact_spec(ev, policy, rates)) by {
                    reveal(classify_artifact_spec);
                }
            }
            Classification::NotEligible
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == priced_gate_spec(ev, policy, rates, threshold),
))]
fn priced_gate(
    ev: MlEvidence,
    policy: MlPolicy,
    rates: MlRates,
    threshold: i128,
) -> Classification {
    let result = if ev.age_days < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidAge)
    } else if ev.quantity < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if policy.retention_days < 0 || threshold < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else {
        match rates.rate_per_unit {
            None => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(rate) if rate < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(rate) => match ev.quantity.checked_mul(rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(monthly_cost) => {
                    if ev.age_days < policy.retention_days {
                        Classification::NotEligible
                    } else {
                        threshold_classification(monthly_cost, threshold)
                    }
                }
            },
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == priced_gate_spec(ev, policy, rates, threshold)) by {
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
    }
    result
}

/// The single threshold decision: a strictly positive monthly cost at or above
/// the threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero into a savings claim.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(cost, threshold),
))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    let result = if cost > 0 && cost >= threshold {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == threshold_classification_spec(cost, threshold)) by {
            reveal(threshold_classification_spec);
        }
    }
    result
}

/// Evaluate a batch of inputs against the authoritative current view,
/// validating each binding before deduplicating by full resource, check, source
/// and stable identity. The first authentic observation wins, and an invalid
/// duplicate cannot suppress a later authentic one. Without an authentic
/// observation, the first invalid result is retained. The same bare ID in
/// another account or source is distinct. A priced, below-threshold, or
/// rate-unresolved result whose identity or observation does not exactly match
/// that view is invalid-binding and never reaches publication totals.
#[cfg(not(inventory_verus))]
pub fn classify_batch(
    view: &AssessmentView<'_>,
    inputs: &[MlInput],
    policy: MlPolicy,
    rates: MlRates,
) -> Vec<MlResult> {
    let mut results: Vec<MlResult> = Vec::new();
    let mut binding_validity: Vec<bool> = Vec::new();
    for input in inputs {
        let mut result = MlResult {
            binding: input.binding.clone(),
            check: input.check,
            evidence: input.evidence,
            classification: classify(input.check, input.evidence, policy, rates),
        };
        let binding_valid = finding_for_result(view, &result).is_some();
        if !binding_valid
            && matches!(
                result.classification,
                Classification::Priced { .. }
                    | Classification::BelowThreshold { .. }
                    | Classification::NotAssessed(NotAssessedReason::MissingRate)
            )
        {
            result.classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        }
        if let Some((existing, existing_valid)) = results
            .iter_mut()
            .zip(binding_validity.iter_mut())
            .find(|(existing, _)| {
                existing.check == input.check
                    && existing.binding.resource == input.binding.resource
                    && existing.binding.source == input.binding.source
                    && existing.binding.stable_id == input.binding.stable_id
            })
        {
            if binding_valid && !*existing_valid {
                *existing = result;
                *existing_valid = true;
            }
            continue;
        }
        results.push(result);
        binding_validity.push(binding_valid);
    }
    results
}

/// Consuming boundary: validates every input against the current view before
/// evaluating publication and publishes only authentic priced items.
#[cfg(not(inventory_verus))]
pub fn assess_ml(view: &AssessmentView<'_>, request: &MlRequest) -> MlAssessment {
    let items = classify_batch(view, &request.inputs, request.policy, request.rates);
    let mut priced_total_monthly_savings: i128 = 0;
    let mut publication: Vec<MlResult> = Vec::new();
    for item in &items {
        if let Classification::Priced { monthly_savings } = item.classification {
            priced_total_monthly_savings =
                priced_total_monthly_savings.saturating_add(monthly_savings);
            publication.push(item.clone());
        }
    }
    MlAssessment {
        items,
        priced_total_monthly_savings,
        publication,
    }
}

/// A Ml projection bound to an evidence finding.
///
/// Authentic values come from [`recommendations`] and an assessment returned by
/// [`assess_ml`]. These public fields are only a projection claim:
/// [`savings_input`] rederives the finding, outcome and amount from the private
/// assessment instead of trusting them. `NotPriced` carries an explicit unpriced
/// reason and never an amount.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    pub check: CheckId,
    pub finding: FindingView<'view>,
    pub outcome: SavingsOutcome,
}

/// The projected pricing outcome. Authentic `Priced` values carry a proven,
/// strictly positive monthly savings figure; the consumer rejects nonpositive
/// or assessment-mismatched public projections.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsOutcome {
    Priced { monthly_savings_micros: i128 },
    NotPriced { reason: NotAssessedReason },
    NotEligible,
    BelowThreshold,
}

#[cfg(not(inventory_verus))]
fn outcome_from_classification(classification: Classification) -> SavingsOutcome {
    match classification {
        Classification::Priced { monthly_savings } => SavingsOutcome::Priced {
            monthly_savings_micros: monthly_savings,
        },
        Classification::BelowThreshold { .. } => SavingsOutcome::BelowThreshold,
        Classification::NotAssessed(reason) => SavingsOutcome::NotPriced { reason },
        Classification::NotEligible => SavingsOutcome::NotEligible,
    }
}

#[cfg(not(inventory_verus))]
impl<'view> SavingsRecommendation<'view> {
    /// The resource ID from the bound finding, never a separate projection claim.
    pub fn subject_id(&self) -> &str {
        self.finding.resource().id.as_str()
    }

    /// Stable check registration key, matching the finding's rule.
    pub fn check_id(&self) -> &'static str {
        self.check.as_str()
    }

    /// The selected provenance's exact evidence reference.
    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    /// The exact period the finding was observed in.
    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    /// The exact rule ID bytes the finding carries for this check.
    pub fn rule_id(&self) -> &[u8] {
        self.finding.finding().rule_id()
    }

    /// The positive priced component, present only for priced outcomes. Zero
    /// and negative public projections return `None`; authentic pricing requires
    /// a positive proven cost at or above the check's threshold.
    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        match self.outcome {
            SavingsOutcome::Priced {
                monthly_savings_micros,
            } if monthly_savings_micros > 0 => Some(monthly_savings_micros),
            SavingsOutcome::Priced { .. }
            | SavingsOutcome::NotPriced { .. }
            | SavingsOutcome::NotEligible
            | SavingsOutcome::BelowThreshold => None,
        }
    }
}

#[cfg(not(inventory_verus))]
fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        // Rank is section-local and can change when a finding is copied into
        // another current section. The underlying observation is the stable
        // historical identity; comparing the whole view would let that old
        // observation back in solely because its rank changed.
        .any(|historical| historical.finding() == finding.finding())
}

#[cfg(not(inventory_verus))]
fn result_identity_matches(result: &MlResult, finding: &FindingView<'_>) -> bool {
    finding.finding().rule_id() == result.check.as_str().as_bytes()
        && result.binding.matches_identity(finding)
}

#[cfg(not(inventory_verus))]
fn result_evidence_matches(result: &MlResult, finding: &FindingView<'_>) -> bool {
    result_identity_matches(result, finding) && result.binding.matches_observation(finding)
}

#[cfg(not(inventory_verus))]
fn source_link_matches(
    section: &SectionView<'_>,
    finding: &FindingView<'_>,
    source: &[u8],
) -> bool {
    section
        .source_links()
        .iter()
        .any(|link| link.resource() == finding.resource() && link.evidence_source() == source)
}

#[cfg(not(inventory_verus))]
fn finding_for_result<'view>(
    view: &AssessmentView<'view>,
    result: &MlResult,
) -> Option<FindingView<'view>> {
    let mut matches = view.sections().iter().flat_map(|section| {
        section.findings().iter().copied().filter(move |finding| {
            result_identity_matches(result, finding)
                && source_link_matches(section, finding, result.binding.source.as_bytes())
                && !is_historical(view, finding)
        })
    });
    let finding = matches.next()?;
    // One current observation per full identity/source/stable ID is required;
    // its exact evidence reference and period must also match the result.
    if matches.next().is_some() || !result_evidence_matches(result, &finding) {
        return None;
    }
    Some(finding)
}

/// Join each assessed Ml result to its exact current-view finding.
/// Active counterexamples (`NotEligible`) produce no recommendation. Priced
/// results carry their proven component; not-assessed and below-threshold
/// results retain an explicit unpriced outcome. A subject with no matching
/// current finding is skipped, never priced at a guess.
#[cfg(not(inventory_verus))]
pub fn recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &MlAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    assessment
        .items
        .iter()
        .filter(|result| !matches!(result.classification, Classification::NotEligible))
        .filter_map(|result| {
            let finding = finding_for_result(view, result)?;
            Some(SavingsRecommendation {
                check: result.check,
                finding,
                outcome: outcome_from_classification(result.classification),
            })
        })
        .collect()
}

/// Render the priced monthly savings as a bounded decimal string in USD
/// micros. `None` when the check did not price the subject or the public
/// projection carries a nonpositive forged outcome. The savings consumer must
/// still validate the originating assessment through [`savings_input`].
#[cfg(not(inventory_verus))]
pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
    recommendation
        .priced_monthly_savings_micros()
        .map(format_priced_amount)
}

#[cfg(not(inventory_verus))]
fn format_priced_amount(micros: i128) -> String {
    let whole = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    if fraction == 0 {
        format!("{whole}.00")
    } else {
        format!("{whole}.{:06}", fraction)
    }
}

#[cfg(not(inventory_verus))]
fn outcome_amount_text(outcome: SavingsOutcome) -> Result<Option<String>, SavingsInputError> {
    match outcome {
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } if monthly_savings_micros <= 0 => Err(SavingsInputError::InvalidAmount),
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } => Ok(Some(format_priced_amount(monthly_savings_micros))),
        SavingsOutcome::NotPriced { .. }
        | SavingsOutcome::NotEligible
        | SavingsOutcome::BelowThreshold => Ok(None),
    }
}

/// Build a report::csv::savings recommendation from an authentic Ml
/// assessment and its current finding. `amount` must be the current proven
/// amount so the borrowed text outlives the input.
///
/// The assessment must come from [`assess_ml`]; its private results are
/// the sole source of the expected outcome and amount. The public recommendation
/// is only a projection claim: its finding, subject, check and outcome must all
/// match that assessment, and nonpositive priced outcomes are rejected. A
/// finding in any historical section is rejected even if an identical finding
/// also remains current; historical identity deliberately ignores section-local
/// rank changes. Unpriced outcomes are never projected.
#[cfg(not(inventory_verus))]
pub fn savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &MlAssessment,
    recommendation: &SavingsRecommendation<'data>,
    amount: Option<&'view str>,
    currency: &'view str,
    billing_period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'view>>, SavingsInputError>
where
    'data: 'view,
{
    if matches!(
        recommendation.outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } if monthly_savings_micros <= 0
    ) {
        return Err(SavingsInputError::InvalidAmount);
    }
    let bound_section = view.sections().iter().find(|section| {
        section
            .findings()
            .iter()
            .any(|finding| finding == &recommendation.finding)
    });
    let Some(bound_section) = bound_section else {
        return Ok(None);
    };
    if is_historical(view, &recommendation.finding)
        || !source_link_matches(
            bound_section,
            &recommendation.finding,
            recommendation.finding.finding().evidence_source(),
        )
    {
        return Ok(None);
    }
    let mut matching_results = assessment.items().iter().filter(|result| {
        result.check == recommendation.check
            && result_evidence_matches(result, &recommendation.finding)
            && source_link_matches(
                bound_section,
                &recommendation.finding,
                result.binding.source.as_bytes(),
            )
    });
    let result = matching_results
        .next()
        .ok_or(SavingsInputError::InvalidAmount)?;
    if matching_results.next().is_some() {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_finding =
        finding_for_result(view, result).ok_or(SavingsInputError::InvalidAmount)?;
    if recommendation.finding != expected_finding {
        return Err(SavingsInputError::InvalidAmount);
    }
    let actual_outcome = outcome_from_classification(result.classification);
    if recommendation.outcome != actual_outcome {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_amount = outcome_amount_text(actual_outcome)?;
    if amount != expected_amount.as_deref() {
        return Err(SavingsInputError::InvalidAmount);
    }
    if expected_amount.is_none() {
        return Ok(None);
    }
    SavingsRecommendationInput::new(expected_finding, amount, currency, billing_period).map(Some)
}

/// Current-only recommendations for the existing report::csv::savings consumer.
/// Exact historical findings are excluded individually; a new observation with
/// the same stable subject ID remains eligible after replacing an older one.
#[cfg(not(inventory_verus))]
pub fn current_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &MlAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    recommendations(view, assessment)
}

#[cfg(not(inventory_verus))]
use crate::evidence::fact::{EvidenceReference, StableId};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;

#[cfg(test)]
mod tests {
    include!("wml03/tests.rs");
}
