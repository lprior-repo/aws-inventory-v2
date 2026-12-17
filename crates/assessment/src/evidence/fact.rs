mod decision;
mod revocation;

use sha2::{Digest, Sha256};

pub use decision::{
    AmountBasis, BASIS_ABSENT, BASIS_GROSS, BASIS_INCREMENTAL, BASIS_KNOWN_ZERO, BASIS_UNCERTAIN,
    CoverageClass, MAX_CONFIDENCE_PERMILLE, NextAction, ReasonCode,
};
use decision::{
    BasisGateDecision, COVERAGE_FRESH, COVERAGE_NO_COVERAGE, COVERAGE_PARTIAL, COVERAGE_STALE,
    COVERAGE_UNREADABLE, ExistingKeyDecision, REASON_FIELD_ABSENT, REASON_NONE,
    REASON_PARTIAL_COVERAGE, REASON_RULE_VERSION_MISMATCH, REASON_SOURCE_UNREADABLE,
    REASON_STALE_WINDOW, REASON_SUPPRESSION_EXPIRED, amount_basis_code, basis_code_gate,
    envelope_gate, estimate_is_absent, estimate_is_known_zero, existing_key_decision, next_action,
};

pub const MAX_RULE_ID_BYTES: usize = 256;
pub const MAX_RULE_VERSION_BYTES: usize = 64;
pub const MAX_SUBJECT_KEY_BYTES: usize = 256;
pub const MAX_EVIDENCE_SOURCE_BYTES: usize = 128;
pub const MAX_SCOPE_ID_BYTES: usize = 128;
pub const MAX_PROVENANCE_SOURCES: usize = 8;

fn coverage_discriminant(coverage_class: CoverageClass) -> u8 {
    match coverage_class {
        CoverageClass::Fresh => COVERAGE_FRESH,
        CoverageClass::Stale => COVERAGE_STALE,
        CoverageClass::Partial => COVERAGE_PARTIAL,
        CoverageClass::NoCoverage => COVERAGE_NO_COVERAGE,
        CoverageClass::Unreadable => COVERAGE_UNREADABLE,
    }
}

fn reason_discriminant(reason_code: ReasonCode) -> u8 {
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
pub const STABLE_ID_BYTES: usize = 32;
pub const MAX_LOG_ENTRIES: usize = 1024;
pub const LENGTH_PREFIX_BYTES: usize = 8;
const DOMAIN_TAG: u8 = 0xA1;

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
    #[error("finding log allocation failed")]
    AllocationFailed,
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
    pub fn max_bytes(self) -> usize {
        match self {
            Field::RuleId => MAX_RULE_ID_BYTES,
            Field::RuleVersion => MAX_RULE_VERSION_BYTES,
            Field::SubjectKey => MAX_SUBJECT_KEY_BYTES,
            Field::EvidenceSource => MAX_EVIDENCE_SOURCE_BYTES,
            Field::ScopeId => MAX_SCOPE_ID_BYTES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StableId([u8; STABLE_ID_BYTES]);

impl StableId {
    pub fn as_bytes(&self) -> &[u8; STABLE_ID_BYTES] {
        &self.0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObservationKey {
    stable_id: [u8; STABLE_ID_BYTES],
    period: u64,
}

impl ObservationKey {
    pub fn stable_id(&self) -> StableId {
        StableId(self.stable_id)
    }

    pub fn period(&self) -> u64 {
        self.period
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(left: ObservationKey, right: ObservationKey) -> bool[left.stable_id() == right.stable_id() && left.period() == right.period()])
)]
#[cfg_attr(inventory_verus, verus_spec(observation_keys_match => ensures
    observation_keys_match == (left.stable_id == right.stable_id && left.period == right.period),
))]
pub fn observation_keys_match(left: ObservationKey, right: ObservationKey) -> bool {
    decision::observation_key_eq(left.stable_id == right.stable_id, left.period, right.period)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eligibility {
    Eligible,
    DefaultResource,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScopeId {
    bytes: [u8; MAX_SCOPE_ID_BYTES],
    len: u16,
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

    pub fn as_bytes(&self) -> &[u8] {
        match self.bytes.get(..usize::from(self.len)) {
            Some(bytes) => bytes,
            None => &[],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceScope {
    Known(ScopeId),
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvidenceContext {
    eligibility: Eligibility,
    scope: ResourceScope,
}

impl EvidenceContext {
    pub fn known(eligibility: Eligibility, scope_id: &[u8]) -> Result<Self, FactError> {
        Ok(Self {
            eligibility,
            scope: ResourceScope::Known(ScopeId::new(scope_id)?),
        })
    }

    pub fn unknown_scope(eligibility: Eligibility) -> Self {
        Self {
            eligibility,
            scope: ResourceScope::Unknown,
        }
    }

    pub fn eligibility(&self) -> Eligibility {
        self.eligibility
    }

    pub fn scope(&self) -> ResourceScope {
        self.scope
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EvidenceReference([u8; STABLE_ID_BYTES]);

impl EvidenceReference {
    pub fn from_bytes(bytes: [u8; STABLE_ID_BYTES]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; STABLE_ID_BYTES] {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvidenceProvenance {
    source: [u8; MAX_EVIDENCE_SOURCE_BYTES],
    source_len: u16,
    evidence_reference: EvidenceReference,
    observation: Envelope,
}

impl EvidenceProvenance {
    fn new(
        source: &[u8],
        evidence_reference: EvidenceReference,
        observation: Envelope,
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
            evidence_reference,
            observation,
        })
    }

    pub fn source(&self) -> &[u8] {
        match self.source.get(..usize::from(self.source_len)) {
            Some(source) => source,
            None => &[],
        }
    }

    pub fn evidence_reference(&self) -> EvidenceReference {
        self.evidence_reference
    }

    pub fn context(&self) -> &EvidenceContext {
        &self.observation.0.context
    }

    pub fn observation(&self) -> &Envelope {
        &self.observation
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Envelope(decision::Evidence<EvidenceContext>);

impl Envelope {
    pub fn new(
        context: EvidenceContext,
        coverage_class: CoverageClass,
        reason_code: ReasonCode,
        observed_at_ms: u64,
        confidence_permille: u16,
        amount_basis: AmountBasis,
    ) -> Result<Self, FactError> {
        let code = amount_basis_code(amount_basis);
        if amount_basis == AmountBasis::KnownZero
            && (context.eligibility != Eligibility::Eligible
                || matches!(context.scope, ResourceScope::Unknown))
        {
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

    pub fn from_code(
        context: EvidenceContext,
        coverage_class: CoverageClass,
        reason_code: ReasonCode,
        observed_at_ms: u64,
        confidence_permille: u16,
        code: u8,
        amount_micros: u64,
    ) -> Result<Self, FactError> {
        let basis =
            match basis_code_gate(code, coverage_discriminant(coverage_class), amount_micros) {
                BasisGateDecision::BasisCodeConflict { code: c } => {
                    return Err(FactError::BasisCodeConflict { code: c });
                }
                BasisGateDecision::Accept { basis: b } => b,
            };
        Self::new(
            context,
            coverage_class,
            reason_code,
            observed_at_ms,
            confidence_permille,
            basis,
        )
    }

    pub fn coverage_class(&self) -> CoverageClass {
        self.0.coverage_class
    }

    pub fn reason_code(&self) -> ReasonCode {
        self.0.reason_code
    }

    pub fn context(&self) -> EvidenceContext {
        self.0.context
    }

    pub fn next_action(&self) -> NextAction {
        if self.context().eligibility() != Eligibility::Eligible {
            return NextAction::ReviewEligibility;
        }
        if matches!(self.context().scope(), ResourceScope::Unknown) {
            return NextAction::ResolveScope;
        }
        next_action(
            self.coverage_class(),
            self.reason_code(),
            self.amount_basis(),
        )
    }

    pub fn observed_at_ms(&self) -> u64 {
        self.0.observed_at_ms
    }

    pub fn confidence_permille(&self) -> u16 {
        self.0.confidence_permille
    }

    pub fn amount_basis(&self) -> AmountBasis {
        self.0.amount_basis
    }

    pub fn amount_basis_code(&self) -> u8 {
        amount_basis_code(self.amount_basis())
    }

    pub fn estimate_is_absent(&self) -> bool {
        estimate_is_absent(self.amount_basis())
    }

    pub fn estimate_is_known_zero(&self) -> bool {
        estimate_is_known_zero(self.amount_basis())
    }

    pub fn coverage_rank(self) -> u8 {
        match self.coverage_class() {
            CoverageClass::Fresh => 0,
            CoverageClass::Partial => 1,
            CoverageClass::Stale => 2,
            CoverageClass::Unreadable => 3,
            CoverageClass::NoCoverage => 4,
        }
    }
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finding {
    rule_id: [u8; MAX_RULE_ID_BYTES],
    rule_id_len: u16,
    rule_version: [u8; MAX_RULE_VERSION_BYTES],
    rule_version_len: u16,
    subject_key: [u8; MAX_SUBJECT_KEY_BYTES],
    subject_key_len: u16,
    stable_id: [u8; STABLE_ID_BYTES],
    identity_id: [u8; STABLE_ID_BYTES],
    period: u64,
    envelope: Envelope,
    provenance: [EvidenceProvenance; MAX_PROVENANCE_SOURCES],
    provenance_len: u8,
}

impl Finding {
    pub fn new(
        rule_id: &[u8],
        rule_version: &[u8],
        subject_key: &[u8],
        evidence_source: &[u8],
        evidence_reference: EvidenceReference,
        period: u64,
        envelope: Envelope,
    ) -> Result<Self, FactError> {
        validate_field(rule_id, Field::RuleId)?;
        validate_field(rule_version, Field::RuleVersion)?;
        validate_field(subject_key, Field::SubjectKey)?;
        validate_field(evidence_source, Field::EvidenceSource)?;
        let stable_id = stable_digest(rule_id, rule_version, subject_key, evidence_source)?;
        let identity_id = identity_digest(rule_id, rule_version, subject_key)?;
        let provenance = EvidenceProvenance::new(evidence_source, evidence_reference, envelope)?;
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
            envelope,
            provenance: [provenance; MAX_PROVENANCE_SOURCES],
            provenance_len: 1,
        })
    }

    fn identity(&self) -> decision::Identity<'_> {
        decision::Identity {
            rule: self.rule_id(),
            version: self.rule_version(),
            subject: self.subject_key(),
            period: self.period,
        }
    }

    pub fn rule_id(&self) -> &[u8] {
        match self.rule_id.get(..usize::from(self.rule_id_len)) {
            Some(field) => field,
            None => &[],
        }
    }

    pub fn rule_version(&self) -> &[u8] {
        match self.rule_version.get(..usize::from(self.rule_version_len)) {
            Some(field) => field,
            None => &[],
        }
    }

    pub fn subject_key(&self) -> &[u8] {
        match self.subject_key.get(..usize::from(self.subject_key_len)) {
            Some(field) => field,
            None => &[],
        }
    }

    pub fn evidence_source(&self) -> &[u8] {
        self.selected_provenance().source()
    }

    pub fn selected_provenance(&self) -> &EvidenceProvenance {
        &self.provenance[0]
    }

    pub fn selected_context(&self) -> EvidenceContext {
        *self.selected_provenance().context()
    }

    pub fn provenance(&self) -> &[EvidenceProvenance] {
        match self.provenance.get(..usize::from(self.provenance_len)) {
            Some(provenance) => provenance,
            None => &[],
        }
    }

    pub fn stable_id(&self) -> StableId {
        StableId(self.stable_id)
    }

    pub fn period(&self) -> u64 {
        self.period
    }

    pub fn envelope(&self) -> &Envelope {
        &self.envelope
    }

    pub fn observation_key(&self) -> ObservationKey {
        ObservationKey {
            stable_id: self.identity_id,
            period: self.period,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DedupOutcome {
    Added,
    Duplicate { observation_key: ObservationKey },
    Replaced { observation_key: ObservationKey },
}

#[derive(Debug, Default)]
pub struct FindingLog {
    entries: Vec<Finding>,
    revoked: Vec<(ObservationKey, u64)>,
}

impl FindingLog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_observation(
        &mut self,
        input: ObservationInput<'_>,
    ) -> Result<DedupOutcome, FactError> {
        let result = Envelope::new(
            input.context,
            input.coverage_class,
            input.reason_code,
            input.observed_at_ms,
            input.confidence_permille,
            input.amount_basis,
        )
        .and_then(|envelope| {
            Finding::new(
                input.rule_id,
                input.rule_version,
                input.subject_key,
                input.evidence_source,
                input.evidence_reference,
                input.period,
                envelope,
            )
        });
        match result {
            Ok(finding) => self.record(&finding),
            Err(error) => {
                if observation_requires_revocation(&input) {
                    self.reject_observation(&input);
                }
                Err(error)
            }
        }
    }

    pub fn record(&mut self, finding: &Finding) -> Result<DedupOutcome, FactError> {
        let existing = self
            .entries
            .iter_mut()
            .enumerate()
            .find(|(_, entry)| decision::finding_matches(entry.identity(), finding.identity()));
        if let Some((index, stored)) = existing {
            let result = merge_finding(stored, finding);
            if result.is_err()
                && stored.envelope.next_action() == NextAction::Assess
                && (finding.envelope.next_action() != NextAction::Assess
                    || stored.envelope.context() != finding.envelope.context())
            {
                self.revoke(index, finding.envelope.observed_at_ms());
            }
            return result;
        }
        self.insert_finding(finding)
    }

    pub fn entries(&self) -> &[Finding] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn merge_finding(stored: &mut Finding, incoming: &Finding) -> Result<DedupOutcome, FactError> {
    let replace = replace_envelope(&stored.envelope, &incoming.envelope)?;
    let context = merge_context(stored.envelope.context(), incoming.envelope.context());
    let same_explanation = stored.envelope.coverage_class() == incoming.envelope.coverage_class()
        && stored.envelope.reason_code() == incoming.envelope.reason_code()
        && stored.envelope.confidence_permille() == incoming.envelope.confidence_permille()
        && stored.envelope.amount_basis() == incoming.envelope.amount_basis();
    let incoming_context = same_explanation
        && context != stored.envelope.context()
        && context == incoming.envelope.context();
    let prior = stored.selected_provenance();
    let candidate = incoming.selected_provenance();
    let equivalent = same_explanation && prior.context() == candidate.context();
    let prefer_source = equivalent
        && stored.envelope.observed_at_ms() == incoming.envelope.observed_at_ms()
        && (candidate.source(), candidate.evidence_reference.as_bytes())
            < (prior.source(), prior.evidence_reference.as_bytes());
    let (selected, incoming_selected) = decision::select(
        stored.envelope.0,
        incoming.envelope.0,
        replace || incoming_context || prefer_source,
        equivalent,
    );
    let selected = Envelope(decision::Evidence {
        context,
        ..selected
    });
    if selected.estimate_is_known_zero()
        && (context.eligibility() != Eligibility::Eligible
            || matches!(context.scope, ResourceScope::Unknown))
    {
        return Err(FactError::UnverifiedKnownZero);
    }
    let unseen = || {
        incoming
            .provenance()
            .iter()
            .filter(|source| !stored.provenance().contains(source))
    };
    let available = MAX_PROVENANCE_SOURCES.saturating_sub(usize::from(stored.provenance_len));
    let additional = unseen().count();
    if additional > available {
        return Err(FactError::ProvenanceFull {
            capacity: MAX_PROVENANCE_SOURCES,
        });
    }
    let observation_key = stored.observation_key();
    if additional == 0 && selected == stored.envelope && (!incoming_selected || prior == candidate)
    {
        return Ok(DedupOutcome::Duplicate { observation_key });
    }
    if additional != 0 {
        for source in incoming.provenance() {
            if !stored.provenance().contains(source) {
                let slot = stored
                    .provenance
                    .get_mut(usize::from(stored.provenance_len))
                    .ok_or(FactError::ProvenanceFull {
                        capacity: MAX_PROVENANCE_SOURCES,
                    })?;
                *slot = *source;
                stored.provenance_len = stored.provenance_len.saturating_add(1);
            }
        }
    }
    if incoming_selected {
        let source = incoming.selected_provenance();
        if stored.selected_provenance() != source {
            let index = stored
                .provenance()
                .iter()
                .position(|candidate| candidate == source)
                .ok_or(FactError::ProvenanceFull {
                    capacity: MAX_PROVENANCE_SOURCES,
                })?;
            stored.provenance.swap(0, index);
        }
        stored.stable_id = incoming.stable_id;
    }
    stored.envelope = selected;
    Ok(DedupOutcome::Replaced { observation_key })
}

fn observation_requires_revocation(input: &ObservationInput<'_>) -> bool {
    input.context.eligibility() != Eligibility::Eligible
        || matches!(input.context.scope(), ResourceScope::Unknown)
        || input.coverage_class != CoverageClass::Fresh
        || input.reason_code != ReasonCode::None
        || !matches!(
            input.amount_basis,
            AmountBasis::Gross { .. } | AmountBasis::KnownZero
        )
}

fn merge_context(existing: EvidenceContext, incoming: EvidenceContext) -> EvidenceContext {
    let eligibility = if existing.eligibility == Eligibility::DefaultResource
        || incoming.eligibility == Eligibility::DefaultResource
    {
        Eligibility::DefaultResource
    } else if existing.eligibility == incoming.eligibility {
        existing.eligibility
    } else {
        Eligibility::Unknown
    };
    let scope = match (existing.scope, incoming.scope) {
        (ResourceScope::Known(left), ResourceScope::Known(right)) if left == right => {
            ResourceScope::Known(left)
        }
        _ => ResourceScope::Unknown,
    };
    EvidenceContext { eligibility, scope }
}

fn replace_envelope(existing: &Envelope, incoming: &Envelope) -> Result<bool, FactError> {
    let facts = decision::ExistingKeyFacts {
        existing_code: existing.amount_basis_code(),
        incoming_code: incoming.amount_basis_code(),
        existing_amount: envelope_amount_micros(existing),
        incoming_amount: envelope_amount_micros(incoming),
        existing_absent: existing.estimate_is_absent(),
        incoming_absent: incoming.estimate_is_absent(),
        existing_confidence: existing.confidence_permille(),
        incoming_confidence: incoming.confidence_permille(),
        existing_rank: existing.coverage_rank(),
        incoming_rank: incoming.coverage_rank(),
    };
    let adverse = match existing_key_decision(facts) {
        ExistingKeyDecision::Conflict {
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
        ExistingKeyDecision::ReplaceAdverse => true,
        ExistingKeyDecision::Duplicate => false,
    };
    decision::resolve_review(
        existing.coverage_class() == incoming.coverage_class(),
        existing.reason_code(),
        incoming.reason_code(),
        adverse,
    )
    .ok_or(FactError::ConflictingReview {
        existing: existing.reason_code(),
        incoming: incoming.reason_code(),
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

fn envelope_amount_micros(envelope: &Envelope) -> u64 {
    match envelope.amount_basis() {
        AmountBasis::Gross { usd_micros } => usd_micros,
        AmountBasis::Incremental { usd_micros } => usd_micros,
        AmountBasis::Uncertain { usd_micros } => usd_micros,
        AmountBasis::Absent | AmountBasis::KnownZero => 0,
    }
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
    let mut hasher = Sha256::new();
    hasher.update([DOMAIN_TAG]);
    for (field, name) in [
        (rule_id, Field::RuleId),
        (rule_version, Field::RuleVersion),
        (subject_key, Field::SubjectKey),
        (evidence_source, Field::EvidenceSource),
    ] {
        validate_field(field, name)?;
        let length = u64::try_from(field.len()).map_err(|_| FactError::FieldTooLong {
            field: name,
            len: field.len(),
            max: name.max_bytes(),
        })?;
        hasher.update(length.to_le_bytes());
        hasher.update(field);
    }
    Ok(hasher.finalize().into())
}

fn identity_digest(
    rule_id: &[u8],
    rule_version: &[u8],
    subject_key: &[u8],
) -> Result<[u8; STABLE_ID_BYTES], FactError> {
    let mut hasher = Sha256::new();
    hasher.update([DOMAIN_TAG]);
    for (field, name) in [
        (rule_id, Field::RuleId),
        (rule_version, Field::RuleVersion),
        (subject_key, Field::SubjectKey),
    ] {
        validate_field(field, name)?;
        let length = u64::try_from(field.len()).map_err(|_| FactError::FieldTooLong {
            field: name,
            len: field.len(),
            max: name.max_bytes(),
        })?;
        hasher.update(length.to_le_bytes());
        hasher.update(field);
    }
    Ok(hasher.finalize().into())
}

#[cfg(kani)]
mod proofs;
