mod decision;
mod revocation;

use revocation::merge_context;
use sha2::{Digest, Sha256};

pub use decision::{
    AmountBasis, BASIS_ABSENT, BASIS_GROSS, BASIS_INCREMENTAL, BASIS_KNOWN_ZERO, BASIS_UNCERTAIN,
    CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceProvenance, EvidenceReference,
    Finding, MAX_CONFIDENCE_PERMILLE, MAX_EVIDENCE_SOURCE_BYTES, MAX_PROVENANCE_SOURCES,
    MAX_RULE_ID_BYTES, MAX_RULE_VERSION_BYTES, MAX_SCOPE_ID_BYTES, MAX_SUBJECT_KEY_BYTES,
    NextAction, ObservationKey, ReasonCode, ResourceScope, STABLE_ID_BYTES, ScopeId,
    SnapshotEnvelope, StableId, observation_keys_match,
};
use decision::{
    Attribution, BasisGateDecision, COVERAGE_FRESH, COVERAGE_NO_COVERAGE, COVERAGE_PARTIAL,
    COVERAGE_STALE, COVERAGE_UNREADABLE, Merge, REASON_FIELD_ABSENT, REASON_NONE,
    REASON_PARTIAL_COVERAGE, REASON_RULE_VERSION_MISMATCH, REASON_SOURCE_UNREADABLE,
    REASON_STALE_WINDOW, REASON_SUPPRESSION_EXPIRED, amount_basis_code, basis_code_gate,
    envelope_gate,
};

const fn coverage_discriminant(coverage_class: CoverageClass) -> u8 {
    match coverage_class {
        CoverageClass::Fresh => COVERAGE_FRESH,
        CoverageClass::Stale => COVERAGE_STALE,
        CoverageClass::Partial => COVERAGE_PARTIAL,
        CoverageClass::NoCoverage => COVERAGE_NO_COVERAGE,
        CoverageClass::Unreadable => COVERAGE_UNREADABLE,
    }
}

const fn reason_discriminant(reason_code: ReasonCode) -> u8 {
    match reason_code {
        ReasonCode::FieldAbsent => REASON_FIELD_ABSENT,
        ReasonCode::PartialCoverage => REASON_PARTIAL_COVERAGE,
        ReasonCode::StaleWindow => REASON_STALE_WINDOW,
        ReasonCode::SourceUnreadable => REASON_SOURCE_UNREADABLE,
        ReasonCode::RuleVersionMismatch => REASON_RULE_VERSION_MISMATCH,
        ReasonCode::SuppressionExpired => REASON_SUPPRESSION_EXPIRED,
        ReasonCode::None => REASON_NONE,
    }
}
pub const MAX_LOG_ENTRIES: usize = 1024;
const MAX_INVALID_REPLAYS: usize = MAX_LOG_ENTRIES;
pub const LENGTH_PREFIX_BYTES: usize = 8;
const DOMAIN_TAG: u8 = 0xA1;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FactError {
    #[error("field {field} is empty")]
    EmptyField { field: Field },
    #[error("field {field} has {len} bytes, max {max}")]
    FieldTooLong {
        field: Field,
        len: usize,
        max: usize,
    },
    #[error("observation time is outside the inventory epoch range")]
    InvalidObservationTime,
    #[error("confidence_permille {value} exceeds max")]
    ConfidenceOutOfRange { value: u16 },
    #[error("basis code {code} conflicts with absent/zero exclusivity")]
    BasisCodeConflict { code: u8 },
    #[error("conflicting review reasons: {existing:?} vs {incoming:?}")]
    ConflictingReview {
        existing: ReasonCode,
        incoming: ReasonCode,
    },
    #[error("finding log at capacity {capacity}")]
    LogFull { capacity: usize },
    #[error("finding provenance at capacity {capacity}")]
    ProvenanceFull { capacity: usize },
    #[error("invalid replay tracking at capacity {capacity}")]
    InvalidReplayFull { capacity: usize },
    #[error("finding log allocation failed")]
    AllocationFailed,
    #[error("a ledger snapshot is not a single source observation")]
    AggregateObservation,
    #[error("observation does not supersede a revoked finding")]
    RevokedObservation,
    #[error("known-zero evidence requires an eligible resource and known scope")]
    UnverifiedKnownZero,
    #[error("output buffer needs {needed} bytes but has {available}")]
    OutputTooSmall { needed: usize, available: usize },
    #[error(
        "envelope inconsistent: coverage {coverage_class:?} reason {reason_code:?} basis code {basis_code}"
    )]
    EnvelopeInconsistent {
        coverage_class: CoverageClass,
        reason_code: ReasonCode,
        basis_code: u8,
    },
    #[error(
        "conflicting observation for same key: existing basis code {existing_code} vs incoming {incoming_code}, amounts {existing_amount} vs {incoming_amount}"
    )]
    ConflictingObservation {
        existing_code: u8,
        incoming_code: u8,
        existing_amount: u64,
        incoming_amount: u64,
    },
}

map_failure!(std::collections::TryReserveError => FactError::AllocationFailed);

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    RuleId,
    RuleVersion,
    SubjectKey,
    EvidenceSource,
    ScopeId,
}

impl std::fmt::Display for Field {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            Field::RuleId => "rule_id",
            Field::RuleVersion => "rule_version",
            Field::SubjectKey => "subject_key",
            Field::EvidenceSource => "evidence_source",
            Field::ScopeId => "scope_id",
        };
        f.write_str(name)
    }
}

impl Field {
    #[must_use]
    pub const fn max_bytes(self) -> usize {
        match self {
            Field::RuleId => MAX_RULE_ID_BYTES,
            Field::RuleVersion => MAX_RULE_VERSION_BYTES,
            Field::SubjectKey => MAX_SUBJECT_KEY_BYTES,
            Field::EvidenceSource => MAX_EVIDENCE_SOURCE_BYTES,
            Field::ScopeId => MAX_SCOPE_ID_BYTES,
        }
    }
}

impl ScopeId {
    pub fn new(bytes: &[u8]) -> Result<Self, FactError> {
        let value = fixed_field::<MAX_SCOPE_ID_BYTES>(bytes, Field::ScopeId)?;
        let len = u16::try_from(bytes.len()).map_err(|_| FactError::FieldTooLong {
            field: Field::ScopeId,
            len: bytes.len(),
            max: MAX_SCOPE_ID_BYTES,
        })?;
        Ok(Self { bytes: value, len })
    }
}

impl EvidenceContext {
    pub fn known(eligibility: Eligibility, scope_id: &[u8]) -> Result<Self, FactError> {
        Ok(Self {
            eligibility,
            scope: ResourceScope::Known(ScopeId::new(scope_id)?),
        })
    }
}

impl EvidenceProvenance {
    fn new(
        source: &[u8],
        evidence_reference: &EvidenceReference,
        observation: &SnapshotEnvelope,
    ) -> Result<Self, FactError> {
        let source_bytes = fixed_field::<MAX_EVIDENCE_SOURCE_BYTES>(source, Field::EvidenceSource)?;
        let source_len = u16::try_from(source.len()).map_err(|_| FactError::FieldTooLong {
            field: Field::EvidenceSource,
            len: source.len(),
            max: MAX_EVIDENCE_SOURCE_BYTES,
        })?;
        Ok(Self {
            source: source_bytes,
            source_len,
            evidence_reference: *evidence_reference,
            observation: *observation,
        })
    }

    fn attribution(&self) -> (&[u8], &[u8; STABLE_ID_BYTES], Option<&[u8]>) {
        let scope = match &self.context().scope {
            ResourceScope::Known(id) => Some(id.as_bytes()),
            ResourceScope::Unknown => None,
        };
        (self.source(), self.evidence_reference.as_bytes(), scope)
    }

    fn merge_attribution(
        &self,
        candidate: &Self,
        unchanged_context: bool,
        position: Option<usize>,
    ) -> Attribution {
        let priority = |source: &Self| {
            let original = source.context();
            decision::priority(
                original.eligibility == Eligibility::DefaultResource,
                original.eligibility == Eligibility::Unknown,
                matches!(original.scope, ResourceScope::Unknown),
            )
        };
        Attribution {
            prior_priority: priority(self),
            incoming_priority: priority(candidate),
            sorts_first: candidate.attribution() < self.attribution(),
            unchanged_context,
            position,
        }
    }

    fn secondary_order(&self, other: &Self) -> std::cmp::Ordering {
        let details = |source: &Self| {
            let observation = &source.observation;
            (
                observation.observed_at_ms(),
                coverage_discriminant(observation.coverage_class()),
                reason_discriminant(observation.reason_code()),
                observation.confidence_permille(),
                observation.amount_basis_code(),
                decision::micros(observation.amount_basis()),
                source.context().eligibility == Eligibility::DefaultResource,
                source.context().eligibility == Eligibility::Unknown,
            )
        };
        self.attribution()
            .cmp(&other.attribution())
            .then_with(|| details(self).cmp(&details(other)))
    }
}

impl Envelope {
    pub fn new(input: &EnvelopeInput) -> Result<Self, FactError> {
        let EnvelopeInput {
            context,
            coverage_class,
            reason_code,
            observed_at_ms,
            confidence_permille,
            amount_basis,
        } = *input;
        if i64::try_from(observed_at_ms).is_err() {
            return Err(FactError::InvalidObservationTime);
        }
        let code = amount_basis_code(amount_basis);
        if amount_basis == AmountBasis::KnownZero && !decision::can_assess_context(&context) {
            return Err(FactError::UnverifiedKnownZero);
        }
        match envelope_gate(
            coverage_discriminant(coverage_class),
            reason_discriminant(reason_code),
            code,
            confidence_permille,
        ) {
            decision::EnvelopeGateDecision::ConfidenceOutOfRange { value } => {
                return Err(FactError::ConfidenceOutOfRange { value });
            }
            decision::EnvelopeGateDecision::EnvelopeInconsistent { basis_code } => {
                return Err(FactError::EnvelopeInconsistent {
                    coverage_class,
                    reason_code,
                    basis_code,
                });
            }
            decision::EnvelopeGateDecision::Accept => {}
        }
        Ok(Self(decision::Evidence {
            coverage_class,
            reason_code,
            observed_at_ms,
            confidence_permille,
            amount_basis,
            context,
        }))
    }

    pub fn from_code(input: &CodedEnvelopeInput) -> Result<Self, FactError> {
        let CodedEnvelopeInput {
            context,
            coverage_class,
            reason_code,
            observed_at_ms,
            confidence_permille,
            code,
            amount_micros,
        } = *input;
        let basis =
            match basis_code_gate(code, coverage_discriminant(coverage_class), amount_micros) {
                BasisGateDecision::BasisCodeConflict { code: c } => {
                    return Err(FactError::BasisCodeConflict { code: c });
                }
                BasisGateDecision::Accept { basis: b } => b,
            };
        Self::new(&EnvelopeInput {
            context,
            coverage_class,
            reason_code,
            observed_at_ms,
            confidence_permille,
            amount_basis: basis,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EnvelopeInput {
    pub context: EvidenceContext,
    pub coverage_class: CoverageClass,
    pub reason_code: ReasonCode,
    pub observed_at_ms: u64,
    pub confidence_permille: u16,
    pub amount_basis: AmountBasis,
}

#[derive(Debug, Clone, Copy)]
pub struct CodedEnvelopeInput {
    pub context: EvidenceContext,
    pub coverage_class: CoverageClass,
    pub reason_code: ReasonCode,
    pub observed_at_ms: u64,
    pub confidence_permille: u16,
    pub code: u8,
    pub amount_micros: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct ObservationInput<'a> {
    pub rule_id: &'a [u8],
    pub rule_version: &'a [u8],
    pub subject_key: &'a [u8],
    pub evidence_source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub context: EvidenceContext,
    pub coverage_class: CoverageClass,
    pub reason_code: ReasonCode,
    pub observed_at_ms: u64,
    pub confidence_permille: u16,
    pub amount_basis: AmountBasis,
}

#[derive(Debug, Clone, Copy)]
pub struct FindingInput<'a> {
    pub rule_id: &'a [u8],
    pub rule_version: &'a [u8],
    pub subject_key: &'a [u8],
    pub evidence_source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub envelope: Envelope,
}

impl Finding {
    pub fn new(input: &FindingInput<'_>) -> Result<Self, FactError> {
        let FindingInput {
            rule_id,
            rule_version,
            subject_key,
            evidence_source,
            evidence_reference,
            period,
            envelope,
        } = *input;
        validate_field(rule_id, Field::RuleId)?;
        validate_field(rule_version, Field::RuleVersion)?;
        validate_field(subject_key, Field::SubjectKey)?;
        validate_field(evidence_source, Field::EvidenceSource)?;
        let stable_id = stable_digest(rule_id, rule_version, subject_key, evidence_source)?;
        let identity_id = identity_digest(rule_id, rule_version, subject_key)?;
        let snapshot_envelope_envelope = SnapshotEnvelope(envelope.0);
        let provenance = EvidenceProvenance::new(
            evidence_source,
            &evidence_reference,
            &snapshot_envelope_envelope,
        )?;
        Ok(Self {
            rule_id: fixed_field::<MAX_RULE_ID_BYTES>(rule_id, Field::RuleId)?,
            rule_id_len: u16::try_from(rule_id.len()).map_err(|_| FactError::FieldTooLong {
                field: Field::RuleId,
                len: rule_id.len(),
                max: MAX_RULE_ID_BYTES,
            })?,
            rule_version: fixed_field::<MAX_RULE_VERSION_BYTES>(rule_version, Field::RuleVersion)?,
            rule_version_len: u16::try_from(rule_version.len()).map_err(|_| {
                FactError::FieldTooLong {
                    field: Field::RuleVersion,
                    len: rule_version.len(),
                    max: MAX_RULE_VERSION_BYTES,
                }
            })?,
            subject_key: fixed_field::<MAX_SUBJECT_KEY_BYTES>(subject_key, Field::SubjectKey)?,
            subject_key_len: u16::try_from(subject_key.len()).map_err(|_| {
                FactError::FieldTooLong {
                    field: Field::SubjectKey,
                    len: subject_key.len(),
                    max: MAX_SUBJECT_KEY_BYTES,
                }
            })?,
            stable_id,
            identity_id,
            period,
            envelope: snapshot_envelope_envelope,
            provenance: [provenance; MAX_PROVENANCE_SOURCES],
            provenance_len: 1,
            revoked_through: None,
        })
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DedupOutcome {
    Added,
    Duplicate { observation_key: ObservationKey },
    Replaced { observation_key: ObservationKey },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy)]
struct RevokedObservation {
    key: ObservationKey,
    context: EvidenceContext,
    through: u64,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug)]
pub struct FindingLog {
    entries: Vec<Finding>,
    revoked: Vec<RevokedObservation>,
    invalid_replays: Vec<(ObservationKey, [u8; STABLE_ID_BYTES])>,
}

impl Default for FindingLog {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures decision::unique_finding_keys(result.entries@),))]
    fn default() -> Self {
        Self {
            entries: decision::new_entries(),
            revoked: Vec::new(),
            invalid_replays: Vec::new(),
        }
    }
}

impl FindingLog {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures decision::unique_finding_keys(result.entries@),))]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg_attr(inventory_verus, verus_spec(result =>
        requires decision::unique_finding_keys(old(self).entries@),
        ensures decision::unique_finding_keys(final(self).entries@),
    ))]
    pub fn record_observation(
        &mut self,
        input: ObservationInput<'_>,
    ) -> Result<DedupOutcome, FactError> {
        let result = finding_from_observation(&input);
        match result {
            Ok(finding) => self.record(&finding),
            Err(error) => {
                if validate_field(input.evidence_source, Field::EvidenceSource).is_ok() {
                    self.reject_observation(&input, &error)?;
                }
                Err(error)
            }
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(result =>
        requires decision::unique_finding_keys(old(self).entries@),
        ensures
            decision::unique_finding_keys(final(self).entries@),
            result == Ok(DedupOutcome::Added) ==>
                final(self).entries@.len() == old(self).entries@.len() + 1,
            result == Ok(DedupOutcome::Added) ==>
                decision::finding_key(final(self).entries@[old(self).entries@.len()])
                    == decision::finding_key(*finding),
    ))]
    pub fn record(&mut self, finding: &Finding) -> Result<DedupOutcome, FactError> {
        if finding.provenance_len != 1 || finding.revoked_through.is_some() {
            return Err(FactError::AggregateObservation);
        }
        let identity = decision::finding_identity(finding);
        #[cfg(inventory_verus)]
        proof! { assert(identity.key_view() == decision::finding_key(*finding)); }
        let position = decision::finding_position(&self.entries, identity);
        if let Some(index) = position {
            let mut stored = *self
                .entries
                .get(index)
                .ok_or(FactError::AggregateObservation)?;
            #[cfg(inventory_verus)]
            proof! {
                assert(index < self.entries@.len());
                assert(decision::finding_key(stored) == identity.key_view());
            }
            match decision::cutoff_decision(&stored, finding) {
                decision::CutoffDecision::Proceed => {}
                decision::CutoffDecision::Duplicate(snapshot) => {
                    return Ok(DedupOutcome::Duplicate {
                        observation_key: snapshot.observation_key(),
                    });
                }
                decision::CutoffDecision::Reject => return Err(FactError::RevokedObservation),
            }
            let result = merge_finding(&mut stored, finding);
            #[cfg(inventory_verus)]
            proof! {
                assert(decision::finding_key(stored) == identity.key_view());
            }
            if result.is_err()
                && stored.has_assessment_basis()
                && (finding.envelope.next_action() != NextAction::Assess
                    || stored.envelope.context() != finding.envelope.context())
            {
                let context =
                    merge_context(&stored.envelope.context(), &finding.envelope.context());
                if stored.revoked_through.is_some()
                    && !decision::can_assess_context(&context)
                    && let Some((present_position, absence)) =
                        preferred_absence(&stored, None, &context)
                {
                    let selected = SnapshotEnvelope(decision::Evidence {
                        context,
                        ..absence.observation.0
                    });
                    let stable_id = stable_digest(
                        stored.rule_id(),
                        stored.rule_version(),
                        stored.subject_key(),
                        absence.source(),
                    )?;
                    apply_selection(&mut stored, present_position, &selected, &stable_id);
                } else {
                    #[cfg(inventory_verus)]
                    proof! {
                        assert(decision::unique_finding_keys(self.entries@));
                        assert(index < self.entries@.len());
                        assert(decision::finding_key(self.entries@[index as int])
                            == decision::finding_key(stored));
                    }
                    decision::replace_entry(&mut self.entries, index, &stored);
                    self.revoke(index, Some(finding.envelope.observed_at_ms()));
                    return result;
                }
            }
            #[cfg(inventory_verus)]
            proof! {
                assert(decision::unique_finding_keys(self.entries@));
                assert(index < self.entries@.len());
                assert(decision::finding_key(self.entries@[index as int])
                    == identity.key_view());
                assert(identity.key_view() == decision::finding_key(stored));
            }
            decision::replace_entry(&mut self.entries, index, &stored);
            return result;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert(position.is_none());
            assert(decision::unique_finding_keys(self.entries@));
            assert forall|i: int| 0 <= i < self.entries@.len()
                implies decision::finding_key(self.entries@[i]) != decision::finding_key(*finding) by {
                assert(decision::finding_key(self.entries@[i]) != identity.key_view());
                assert(identity.key_view() == decision::finding_key(*finding));
            }
        }
        self.insert_finding(finding)
    }

    pub fn record_observations_atomic(
        &mut self,
        inputs: &[ObservationInput<'_>],
    ) -> Result<(), FactError> {
        if inputs.len() > MAX_LOG_ENTRIES {
            return Err(FactError::LogFull {
                capacity: MAX_LOG_ENTRIES,
            });
        }
        if inputs.is_empty() {
            return Ok(());
        }
        let mut staged = Self {
            entries: Vec::new(),
            revoked: Vec::new(),
            invalid_replays: Vec::new(),
        };
        staged.entries.try_reserve_exact(self.entries.len())?;
        staged.entries.extend_from_slice(&self.entries);
        staged.entries.try_reserve(inputs.len())?;
        staged.revoked.try_reserve_exact(self.revoked.len())?;
        staged.revoked.extend_from_slice(&self.revoked);
        staged.revoked.try_reserve(inputs.len())?;
        staged
            .invalid_replays
            .try_reserve_exact(self.invalid_replays.len())?;
        staged
            .invalid_replays
            .extend_from_slice(&self.invalid_replays);
        staged.invalid_replays.try_reserve(inputs.len())?;
        for input in inputs {
            staged.record_observation(*input)?;
        }
        *self = staged;
        Ok(())
    }

    #[must_use]
    pub fn entries(&self) -> &[Finding] {
        &self.entries
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    decision::finding_key(*stored) == decision::finding_key(*old(stored)),
))]
fn merge_finding(stored: &mut Finding, incoming: &Finding) -> Result<DedupOutcome, FactError> {
    let context = merge_context(&stored.envelope.context(), &incoming.envelope.context());
    let prior = stored.selected_provenance();
    let candidate = incoming.selected_provenance();
    let position = provenance_position(stored, candidate, incoming)?;
    let observation_key = stored.observation_key();
    let tie = prior.merge_attribution(candidate, context == stored.envelope.context(), position);
    let (incoming_selected, selected) =
        match decision::merge_finding_evidence(stored, incoming, tie, &context) {
            Merge::Conflict {
                existing_code,
                incoming_code,
                existing_amount,
                incoming_amount,
            } => {
                return Err(FactError::ConflictingObservation {
                    existing_code,
                    incoming_code,
                    existing_amount,
                    incoming_amount,
                });
            }
            Merge::ReviewConflict => {
                return Err(FactError::ConflictingReview {
                    existing: stored.envelope.reason_code(),
                    incoming: incoming.envelope.reason_code(),
                });
            }
            Merge::Duplicate => return Ok(DedupOutcome::Duplicate { observation_key }),
            Merge::Update {
                incoming: matched_incoming,
                selected,
            } => (matched_incoming, SnapshotEnvelope(selected)),
        };
    let candidate_index = position.unwrap_or_else(|| usize::from(stored.provenance_len));
    let (selected_index, inner_selected, stable_id) = scoped_selection(
        stored,
        incoming,
        candidate_index,
        incoming_selected,
        &selected,
    )?;
    if position.is_none() {
        let slot = stored
            .provenance
            .get_mut(candidate_index)
            .ok_or(FactError::ProvenanceFull {
                capacity: MAX_PROVENANCE_SOURCES,
            })?;
        *slot = *candidate;
        stored.provenance_len = stored.provenance_len.saturating_add(1);
    }
    apply_selection(stored, selected_index, &inner_selected, &stable_id);
    Ok(DedupOutcome::Replaced { observation_key })
}

fn provenance_position(
    stored: &Finding,
    candidate: &EvidenceProvenance,
    incoming: &Finding,
) -> Result<Option<usize>, FactError> {
    let mut position = None;
    for (index, source) in stored.provenance().iter().enumerate() {
        if source == candidate {
            position = Some(index);
            break;
        }
        if index == 0 {
            continue;
        }
        let observed = source.observation();
        let existing = observed.amount_basis();
        let proposed = incoming.envelope.amount_basis();
        if existing != AmountBasis::Absent
            && proposed != AmountBasis::Absent
            && existing != proposed
        {
            return Err(FactError::ConflictingObservation {
                existing_code: observed.amount_basis_code(),
                incoming_code: incoming.envelope.amount_basis_code(),
                existing_amount: decision::micros(existing),
                incoming_amount: decision::micros(proposed),
            });
        }
        if decision::resolve_review(
            observed.coverage_class() == incoming.envelope.coverage_class(),
            observed.reason_code(),
            incoming.envelope.reason_code(),
            false,
        )
        .is_none()
        {
            return Err(FactError::ConflictingReview {
                existing: observed.reason_code(),
                incoming: incoming.envelope.reason_code(),
            });
        }
    }
    Ok(position)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    decision::finding_key(*stored) == decision::finding_key(*old(stored)),
))]
fn apply_selection(
    stored: &mut Finding,
    selected_index: usize,
    selected: &SnapshotEnvelope,
    stable_id: &[u8; STABLE_ID_BYTES],
) {
    if selected_index != 0 {
        stored.provenance.swap(0, selected_index);
        stored.stable_id = *stable_id;
    }
    if stored.provenance_len > 2
        && let Some(sources) = stored
            .provenance
            .get_mut(1..usize::from(stored.provenance_len))
    {
        sources.sort_unstable_by(EvidenceProvenance::secondary_order);
    }
    stored.envelope = *selected;
}

fn scoped_selection(
    stored: &Finding,
    incoming: &Finding,
    candidate_index: usize,
    incoming_selected: bool,
    selected: &SnapshotEnvelope,
) -> Result<(usize, SnapshotEnvelope, [u8; STABLE_ID_BYTES]), FactError> {
    let context = &selected.0.context;
    let verified = decision::can_assess_context(context);
    if !verified && stored.revoked_through.is_some() {
        let candidate = (candidate_index == stored.provenance().len())
            .then_some((candidate_index, incoming.selected_provenance()));
        if let Some(recovered) = recover_absence(stored, incoming, candidate, context)? {
            return Ok(recovered);
        }
    }
    if !verified && selected.estimate_is_known_zero() {
        return Err(FactError::UnverifiedKnownZero);
    }
    Ok(if incoming_selected {
        (candidate_index, *selected, incoming.stable_id)
    } else {
        (0, *selected, stored.stable_id)
    })
}

fn recover_absence<'a>(
    stored: &'a Finding,
    incoming: &'a Finding,
    candidate: Option<(usize, &'a EvidenceProvenance)>,
    context: &EvidenceContext,
) -> Result<Option<(usize, SnapshotEnvelope, [u8; STABLE_ID_BYTES])>, FactError> {
    let Some((index, absence)) = preferred_absence(stored, candidate, context) else {
        return Ok(None);
    };
    let source = absence.source();
    let stable_id = if source == stored.evidence_source() {
        stored.stable_id
    } else if source == incoming.evidence_source() {
        incoming.stable_id
    } else {
        stable_digest(
            stored.rule_id(),
            stored.rule_version(),
            stored.subject_key(),
            source,
        )?
    };
    let next_selected = SnapshotEnvelope(decision::Evidence {
        context: *context,
        ..absence.observation.0
    });
    Ok(Some((index, next_selected, stable_id)))
}

fn preferred_absence<'a>(
    stored: &'a Finding,
    candidate: Option<(usize, &'a EvidenceProvenance)>,
    context: &EvidenceContext,
) -> Option<(usize, &'a EvidenceProvenance)> {
    stored
        .provenance()
        .iter()
        .enumerate()
        .chain(candidate)
        .filter(|(_, source)| source.observation().estimate_is_absent())
        .reduce(|prior, next| {
            let tie = prior.1.merge_attribution(next.1, false, None);
            match decision::merge(&prior.1.observation.0, &next.1.observation.0, tie, *context) {
                Merge::Update { incoming: true, .. } => next,
                Merge::Conflict { .. }
                | Merge::ReviewConflict
                | Merge::Duplicate
                | Merge::Update { .. } => prior,
            }
        })
}

fn finding_from_observation(input: &ObservationInput<'_>) -> Result<Finding, FactError> {
    Envelope::new(&EnvelopeInput {
        context: input.context,
        coverage_class: input.coverage_class,
        reason_code: input.reason_code,
        observed_at_ms: input.observed_at_ms,
        confidence_permille: input.confidence_permille,
        amount_basis: input.amount_basis,
    })
    .and_then(|envelope| {
        Finding::new(&FindingInput {
            rule_id: input.rule_id,
            rule_version: input.rule_version,
            subject_key: input.subject_key,
            evidence_source: input.evidence_source,
            evidence_reference: input.evidence_reference,
            period: input.period,
            envelope,
        })
    })
}

fn fixed_field<const N: usize>(field: &[u8], field_name: Field) -> Result<[u8; N], FactError> {
    validate_field(field, field_name)?;
    let mut buf = [0u8; N];
    let Some(destination) = buf.get_mut(..field.len()) else {
        return Err(FactError::FieldTooLong {
            field: field_name,
            len: field.len(),
            max: N,
        });
    };
    destination.copy_from_slice(field);
    Ok(buf)
}

fn validate_field(field: &[u8], field_name: Field) -> Result<(), FactError> {
    if field.is_empty() {
        return Err(FactError::EmptyField { field: field_name });
    }
    let max = field_name.max_bytes();
    if field.len() > max {
        return Err(FactError::FieldTooLong {
            field: field_name,
            len: field.len(),
            max,
        });
    }
    Ok(())
}

pub fn frame_into(out: &mut [u8], field: &[u8], field_name: Field) -> Result<usize, FactError> {
    validate_field(field, field_name)?;
    let max_bytes = field_name.max_bytes();
    let Some(needed) = LENGTH_PREFIX_BYTES.checked_add(field.len()) else {
        return Err(FactError::FieldTooLong {
            field: field_name,
            len: field.len(),
            max: max_bytes,
        });
    };
    if out.len() < needed {
        return Err(FactError::OutputTooSmall {
            needed,
            available: out.len(),
        });
    }
    let prefix = u64::try_from(field.len())
        .map_err(|_| FactError::FieldTooLong {
            field: field_name,
            len: field.len(),
            max: max_bytes,
        })?
        .to_le_bytes();
    let Some(prefix_out) = out.get_mut(..LENGTH_PREFIX_BYTES) else {
        return Err(FactError::FieldTooLong {
            field: field_name,
            len: field.len(),
            max: max_bytes,
        });
    };
    prefix_out.copy_from_slice(&prefix);
    let Some(field_out) = out.get_mut(LENGTH_PREFIX_BYTES..needed) else {
        return Err(FactError::FieldTooLong {
            field: field_name,
            len: field.len(),
            max: max_bytes,
        });
    };
    field_out.copy_from_slice(field);
    Ok(needed)
}

pub fn stable_digest(
    rule_id: &[u8],
    rule_version: &[u8],
    subject_key: &[u8],
    evidence_source: &[u8],
) -> Result<[u8; STABLE_ID_BYTES], FactError> {
    let mut hasher = identity_hasher(rule_id, rule_version, subject_key)?;
    hash_field(&mut hasher, evidence_source, Field::EvidenceSource)?;
    Ok(hasher.finalize().into())
}

fn hash_field(hasher: &mut Sha256, field: &[u8], name: Field) -> Result<(), FactError> {
    validate_field(field, name)?;
    let length = u64::try_from(field.len()).map_err(|_| FactError::FieldTooLong {
        field: name,
        len: field.len(),
        max: name.max_bytes(),
    })?;
    hasher.update(length.to_le_bytes());
    hasher.update(field);
    Ok(())
}

fn identity_hasher(
    rule_id: &[u8],
    rule_version: &[u8],
    subject_key: &[u8],
) -> Result<Sha256, FactError> {
    let mut hasher = Sha256::new();
    hasher.update([DOMAIN_TAG]);
    hash_field(&mut hasher, rule_id, Field::RuleId)?;
    hash_field(&mut hasher, rule_version, Field::RuleVersion)?;
    hash_field(&mut hasher, subject_key, Field::SubjectKey)?;
    Ok(hasher)
}

fn identity_digest(
    rule_id: &[u8],
    rule_version: &[u8],
    subject_key: &[u8],
) -> Result<[u8; STABLE_ID_BYTES], FactError> {
    Ok(identity_hasher(rule_id, rule_version, subject_key)?
        .finalize()
        .into())
}

#[cfg(kani)]
mod proofs;
