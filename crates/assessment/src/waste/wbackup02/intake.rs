//! wbackup02 intake — shared evidence-to-savings adapter.
//!
//! Sole common path from backup recovery-point findings to publishable
//! savings claims. Observations enter through the canonical ledger
//! [`FindingLog::record_observation`] keyed on a canonical [`ResourceKey`]
//! subject and evidence source, then one section is published into the
//! caller's [`ViewBuilder`] (add on first publish, replace afterwards).
//! Savings input is constructed only from the CURRENT published section
//! finding; the generic CSV matcher also searches history, so it is never
//! relied on for currentness. A replaced section is retired to history as
//! `Unavailable` by the builder. A failed, ambiguous or conflicting replacement
//! also retires the current section, so a stale price cannot appear current;
//! a successful recovery publishes a fresh assessment.
//!
//! Priced findings use `ReasonCode::None` with a known, eligible scope. When
//! the monthly amount is unavailable, the finding records absent amount
//! evidence (`NoCoverage` / `FieldAbsent` / `Absent`) rather than asserting
//! zero. The subject
//! key is exactly `resource.id` (the view's binding contract); full
//! account/region/kind identity travels in the evidence scope id (the
//! canonical [`ResourceKey::digest`]) and is matched across every retained
//! provenance, so a finding can never be attributed across accounts,
//! regions or kinds. Subject keys longer than the ledger's subject-key bound
//! fail closed. [`BackupIntakeResult`] also exposes the typed classifier
//! outcome next to the ledger outcome, tied to the exact check, evidence,
//! borrowed resource identity, and period used for the same intake.
//!
//! # Borrow model
//!
//! The canonical [`ViewBuilder`] stores borrowed views and binds findings by
//! object identity downstream (redaction binding and the CSV savings matcher
//! compare against the exact `&Finding` stored in the view). A
//! [`FindingLog`]'s entry vector can reallocate and merge entries in place,
//! so borrowing findings from the ledger across observations is unsound.
//! Instead the adapter owns an [`BackupIntake`] arena that interns each
//! distinct resource key, evidence source, section id and published finding
//! as a stable reference the builder borrows for the builder's lifetime.
//! Interning is strictly bounded by [`ARENA_LIMIT`]; exceeding it fails
//! closed with [`BackupIntakeError::Capacity`] and leaves both ledger and
//! builder untouched.

use inventory_core::inventory::{InventoryError, ResourceKey};

use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, ObservationInput, ReasonCode, ResourceScope, stable_digest,
};
use crate::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use crate::report::csv::savings::{BillingPeriod, SavingsRecommendationInput};
use super::{BackupPolicy, Classification, RecoveryPointEvidence, classify};

use std::cell::{Cell, Ref, RefCell};
use std::collections::TryReserveError;
use std::sync::OnceLock;

/// Upper bound on total interned arena entries per [`BackupIntake`]
/// (resource keys, evidence sources, section ids and published findings
/// combined). Deterministic and fail closed: exceeding it is
/// [`BackupIntakeError::Capacity`], never an unbounded leak or a silent
/// reuse.
pub const ARENA_LIMIT: usize = crate::evidence::view::MAX_FINDINGS;

/// Canonical subject key: exactly the recovery point's resource id bytes,
/// which is what the view's binding contract compares against. Account,
/// region and kind identity is not dropped: it is bound through
/// [`recovery_point_scope_id`] and matched on every publish and projection
/// path.
pub fn recovery_point_subject_key(resource: &ResourceKey) -> Vec<u8> {
    resource.id.as_str().as_bytes().to_vec()
}

/// Full-identity scope id for one resource: the canonical, domain-separated
/// [`ResourceKey::digest`] over account, region, kind and id. Fixed 32
/// bytes, so it always fits the ledger scope-id bound; equality on this
/// digest is the cross-account/region/kind isolation check.
pub fn recovery_point_scope_id(resource: &ResourceKey) -> [u8; 32] {
    *resource.digest().as_bytes()
}

/// True when the evidence context scope is exactly this resource's
/// full-identity digest.
fn scope_matches(resource: &ResourceKey, context: &EvidenceContext) -> bool {
    match context.scope() {
        ResourceScope::Known(id) => id.as_bytes() == recovery_point_scope_id(resource),
        ResourceScope::Unknown => false,
    }
}

/// True when the selected envelope AND every retained provenance carry this
/// resource's full-identity scope. A finding merged across accounts,
/// regions or kinds therefore matches nothing and fails closed instead of
/// being attributed to the wrong resource.
fn finding_scope_matches(resource: &ResourceKey, finding: &Finding) -> bool {
    scope_matches(resource, &finding.envelope().context())
        && finding
            .provenance()
            .iter()
            .all(|provenance| scope_matches(resource, provenance.context()))
}

/// Registered checks served by this adapter. The corresponding evidence and
/// resolved storage rates are classified by the executable assessment before
/// a finding can be recorded.
pub const BACKUP_RULE_ID: &[u8] = b"wbackup02.expired_recovery_point";
pub const REDUNDANT_BACKUP_RULE_ID: &[u8] = b"wbackup02.redundant_cross_region_copy";
pub const BACKUP_RULE_VERSION: &[u8] = b"1";

/// Public result of classifying and recording one recovery-point observation.
/// The typed classification remains available beside the generic ledger outcome
/// and is bound to the exact check, resource scope, and period used for intake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupIntakeResult<'resource> {
    intake_outcome: BackupIntakeOutcome,
    check: CheckId,
    classification: Classification,
    evidence: RecoveryPointEvidence,
    resource: &'resource ResourceKey,
    period: u64,
}

impl<'resource> BackupIntakeResult<'resource> {
    pub fn intake_outcome(self) -> BackupIntakeOutcome {
        self.intake_outcome
    }

    pub fn check(self) -> CheckId {
        self.check
    }

    pub fn classification(self) -> Classification {
        self.classification
    }

    pub fn evidence(self) -> RecoveryPointEvidence {
        self.evidence
    }

    pub fn resource(self) -> &'resource ResourceKey {
        self.resource
    }

    pub fn period(self) -> u64 {
        self.period
    }
}

/// Internal ledger entry created only by the classification adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BackupObservation<'a> {
    rule_id: &'a [u8],
    rule_version: &'a [u8],
    resource: &'a ResourceKey,
    evidence_source: &'a [u8],
    evidence_reference: EvidenceReference,
    period: u64,
    observed_at_ms: u64,
    monthly_savings_micros: Option<u64>,
}

/// Identity of one ledger entry as mirrored in the arena: the ledger's
/// finding key, owned so arena lookups never borrow the log.
#[derive(Clone, Debug, PartialEq, Eq)]
struct MirrorKey {
    period: u64,
    rule_id: Vec<u8>,
    rule_version: Vec<u8>,
    subject_key: Vec<u8>,
}

impl MirrorKey {
    fn of(finding: &Finding) -> Self {
        Self {
            period: finding.period(),
            rule_id: finding.rule_id().to_vec(),
            rule_version: finding.rule_version().to_vec(),
            subject_key: finding.subject_key().to_vec(),
        }
    }

    fn matches(&self, finding: &Finding) -> bool {
        finding.period() == self.period
            && finding.rule_id() == self.rule_id.as_slice()
            && finding.rule_version() == self.rule_version.as_slice()
            && finding.subject_key() == self.subject_key.as_slice()
    }
}

/// Errors surfaced by the intake adapter. `ViewError` is not cloneable, so
/// callers should inspect or move this error rather than clone it.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum BackupIntakeError {
    #[error("observation rejected by finding log: {0}")]
    Fact(#[from] FactError),
    #[error("section rejected by view builder: {0}")]
    View(#[from] ViewError),
    #[error("intake arena capacity exhausted (limit {limit})")]
    Capacity { limit: usize },
    #[error("resource identity is ambiguous for this finding key")]
    AmbiguousResourceIdentity,
    #[error("classified monthly savings do not fit the ledger's USD-micros amount")]
    ClassifiedAmountOutOfRange,
    #[error("backup intake arena state is inconsistent")]
    ArenaInvariant,
}

/// Any rejected ledger fact, ambiguous identity, or same-identity conflict
/// makes the previous price unsafe to present as current.
fn should_retire_rejected_observation(error: &BackupIntakeError) -> bool {
    matches!(
        error,
        BackupIntakeError::Fact(_) | BackupIntakeError::AmbiguousResourceIdentity
    )
}
impl From<TryReserveError> for BackupIntakeError {
    fn from(_: TryReserveError) -> Self {
        BackupIntakeError::Capacity { limit: ARENA_LIMIT }
    }
}

/// Outcome of one intake turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupIntakeOutcome {
    /// First observation for this identity; the section was published.
    Published,
    /// Identical re-observation; the current section stays as published.
    Duplicate,
    /// A newer observation superseded the prior one; the section was
    /// replaced and the previous one retired to history as unavailable.
    Replaced,
}

/// Append-only storage for values borrowed by a `ViewBuilder`. Each node is
/// separately allocated and linked through `OnceLock`, so appending never
/// moves an already-published value. The chain is owned by the intake and
/// released normally when it is dropped; it is not a leaked arena.
struct StableNode<T> {
    value: T,
    next: OnceLock<Box<StableNode<T>>>,
}

struct StableArena<T> {
    head: OnceLock<Box<StableNode<T>>>,
}

impl<T> StableArena<T> {
    fn new() -> Self {
        Self {
            head: OnceLock::new(),
        }
    }

    fn find(&self, mut predicate: impl FnMut(&T) -> bool) -> Option<&T> {
        let mut node = self.head.get().map(Box::as_ref);
        while let Some(current) = node {
            if predicate(&current.value) {
                return Some(&current.value);
            }
            node = current.next.get().map(Box::as_ref);
        }
        None
    }

    fn push(&self, value: T) -> Result<&T, BackupIntakeError> {
        let new_node = Box::new(StableNode {
            value,
            next: OnceLock::new(),
        });
        let mut link = &self.head;
        loop {
            match link.get() {
                Some(node) => link = &node.next,
                None => {
                    // BackupIntake is !Sync (its ledger is in RefCell), and
                    // record mutates the ledger before appending. No competing
                    // append can race this slot.
                    if link.set(new_node).is_err() {
                        return Err(BackupIntakeError::ArenaInvariant);
                    }
                    return link
                        .get()
                        .map(|node| &node.value)
                        .ok_or(BackupIntakeError::ArenaInvariant);
                }
            }
        }
    }
}

impl<T> Drop for StableArena<T> {
    fn drop(&mut self) {
        let mut current = self.head.take();
        while let Some(mut node) = current {
            current = node.next.take();
        }
    }
}

/// Owned evidence arena for one assessment run: the ledger plus stable
/// interned identities for everything the view builder borrows. Stable nodes
/// are append-only, which permits subsequent intake turns while prior views
/// still borrow earlier nodes. Dropping the intake releases all nodes.
pub struct BackupIntake {
    log: RefCell<FindingLog>,
    used: Cell<usize>,
    keys: StableArena<ResourceKey>,
    sources: StableArena<Vec<u8>>,
    ids: StableArena<String>,
    findings: StableArena<(MirrorKey, Finding)>,
}

impl Default for BackupIntake {
    fn default() -> Self {
        Self::new()
    }
}

impl BackupIntake {
    /// An empty intake with an empty ledger and arena.
    pub fn new() -> Self {
        Self {
            log: RefCell::new(FindingLog::new()),
            used: Cell::new(0),
            keys: StableArena::new(),
            sources: StableArena::new(),
            ids: StableArena::new(),
            findings: StableArena::new(),
        }
    }

    /// Read-only view of the ledger. The returned guard prevents observing
    /// the ledger while a record turn is mutating it.
    pub fn log(&self) -> Ref<'_, FindingLog> {
        self.log.borrow()
    }

    fn next_slot(&self) -> Result<usize, BackupIntakeError> {
        let used = self.used.get();
        if used >= ARENA_LIMIT {
            return Err(BackupIntakeError::Capacity { limit: ARENA_LIMIT });
        }
        used.checked_add(1)
            .ok_or(BackupIntakeError::Capacity { limit: ARENA_LIMIT })
    }

    fn intern_key<'a>(&'a self, key: &ResourceKey) -> Result<&'a ResourceKey, BackupIntakeError> {
        if let Some(value) = self.keys.find(|owned| owned == key) {
            return Ok(value);
        }
        let next_used = self.next_slot()?;
        let value = self.keys.push(key.clone())?;
        self.used.set(next_used);
        Ok(value)
    }

    fn intern_source<'a>(&'a self, source: &[u8]) -> Result<&'a [u8], BackupIntakeError> {
        if let Some(value) = self.sources.find(|owned| owned.as_slice() == source) {
            return Ok(value.as_slice());
        }
        let next_used = self.next_slot()?;
        let value = self.sources.push(source.to_vec())?;
        self.used.set(next_used);
        Ok(value.as_slice())
    }

    fn intern_id<'a>(&'a self, id: &str) -> Result<&'a str, BackupIntakeError> {
        if let Some(value) = self.ids.find(|owned| owned == id) {
            return Ok(value.as_str());
        }
        let next_used = self.next_slot()?;
        let value = self.ids.push(id.to_owned())?;
        self.used.set(next_used);
        Ok(value.as_str())
    }

    /// Keep every published finding snapshot immutable. If the ledger updates
    /// a stable identity's payload, a new node is appended so historical
    /// builder sections retain the exact finding they originally published.
    fn mirror_finding<'a>(&'a self, entry: &Finding) -> Result<&'a Finding, BackupIntakeError> {
        let key = MirrorKey::of(entry);
        if let Some((_, finding)) = self
            .findings
            .find(|(existing, finding)| *existing == key && *finding == *entry)
        {
            return Ok(finding);
        }
        let next_used = self.next_slot()?;
        let finding = self.findings.push((key, *entry))?;
        self.used.set(next_used);
        Ok(&finding.1)
    }

    /// Classify the actual recovery-point evidence and feed only that result
    /// to the ledger. Callers cannot select a rule or manufacture a savings
    /// amount through this path; rule identity and monthly USD micros are
    /// derived from the executable classifier. The evidence's storage rates
    /// are USD micros per byte-month; classification's result remains USD
    /// micros as it flows into the ledger and its decimal-USD consumers.
    pub fn record_classified<'a, 'resource>(
        &'a self,
        builder: &mut ViewBuilder<'a>,
        check: CheckId,
        evidence: RecoveryPointEvidence,
        policy: BackupPolicy,
        resource: &'resource ResourceKey,
        evidence_source: &'_ [u8],
        evidence_reference: EvidenceReference,
        period: u64,
        observed_at_ms: u64,
        section_id: &str,
    ) -> Result<BackupIntakeResult<'resource>, BackupIntakeError> {
        // The check ID, evidence, policy and provenance metadata are explicit
        // inputs to a single operation so there is no caller-supplied amount
        // or rule ID to drift from the classifier's result.
        let classification = classify(check, evidence, policy);
        let monthly_savings_micros = match classification {
            Classification::Priced { monthly_savings } => match u64::try_from(monthly_savings) {
                Ok(amount) => Some(amount),
                Err(_) => {
                    self.retire_current_section(builder, section_id)?;
                    return Err(BackupIntakeError::ClassifiedAmountOutOfRange);
                }
            },
            Classification::BelowThreshold { .. }
            | Classification::Excluded(_)
            | Classification::NotAssessed(_)
            | Classification::NotEligible => None,
        };
        let rule_id = match check {
            CheckId::ExpiredRecoveryPoint => BACKUP_RULE_ID,
            CheckId::RedundantCrossRegionCopy => REDUNDANT_BACKUP_RULE_ID,
        };
        let intake_outcome = self.record(
            builder,
            BackupObservation {
                rule_id,
                rule_version: BACKUP_RULE_VERSION,
                resource,
                evidence_source,
                evidence_reference,
                period,
                observed_at_ms,
                monthly_savings_micros,
            },
            section_id,
        )?;
        Ok(BackupIntakeResult {
            intake_outcome,
            check,
            classification,
            evidence,
            resource,
            period,
        })
    }

    /// Record the classified observation and publish or replace the current
    /// section carrying it. On any validation failure the ledger rejects the
    /// observation and stale current claims are retired.
    fn record<'a>(
        &'a self,
        builder: &mut ViewBuilder<'a>,
        observation: BackupObservation<'_>,
        section_id: &str,
    ) -> Result<BackupIntakeOutcome, BackupIntakeError> {
        let outcome = match self.record_ledger(observation) {
            Ok(outcome) => outcome,
            Err(error) => {
                if should_retire_rejected_observation(&error) {
                    self.retire_current_section(builder, section_id)?;
                }
                return Err(error);
            }
        };
        if let Err(error) = self.publish_section(builder, observation, section_id) {
            self.retire_current_section(builder, section_id)?;
            return Err(error);
        }
        Ok(match outcome {
            DedupOutcome::Added => BackupIntakeOutcome::Published,
            DedupOutcome::Duplicate { .. } => BackupIntakeOutcome::Duplicate,
            DedupOutcome::Replaced { .. } => BackupIntakeOutcome::Replaced,
        })
    }

    /// Remove a stale current savings claim after a rejected intake turn.
    /// The known section id was interned during its original publication, so
    /// this path requires no new arena capacity.
    fn retire_current_section<'a>(
        &'a self,
        builder: &mut ViewBuilder<'a>,
        section_id: &str,
    ) -> Result<(), BackupIntakeError> {
        if builder.section(section_id).is_none() {
            return Ok(());
        }
        let stable_id = self.intern_id(section_id)?;
        let input = SectionInput {
            id: stable_id,
            status: SectionStatus::Unavailable,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &[],
            scope_explanations: &[],
            observed_at_ms: 0,
        };
        builder.replace_section(input)?;
        Ok(())
    }

    /// Ledger append with the canonical subject key and full-identity
    /// scope. A priced amount maps to gross USD micros; a missing amount is
    /// represented as absent evidence, never as a verified zero.
    fn record_ledger(
        &self,
        observation: BackupObservation<'_>,
    ) -> Result<DedupOutcome, BackupIntakeError> {
        let subject_key = recovery_point_subject_key(observation.resource);
        if observation.evidence_source.is_empty()
            || observation.evidence_source.len() > crate::evidence::fact::MAX_EVIDENCE_SOURCE_BYTES
        {
            return Err(BackupIntakeError::Fact(
                if observation.evidence_source.is_empty() {
                    FactError::EmptyField {
                        field: crate::evidence::fact::Field::EvidenceSource,
                    }
                } else {
                    FactError::FieldTooLong {
                        field: crate::evidence::fact::Field::EvidenceSource,
                        len: observation.evidence_source.len(),
                        max: crate::evidence::fact::MAX_EVIDENCE_SOURCE_BYTES,
                    }
                },
            ));
        }
        {
            let log = self.log.borrow();
            let same_key = log.entries().iter().any(|entry| {
                entry.rule_id() == observation.rule_id
                    && entry.rule_version() == observation.rule_version
                    && entry.subject_key() == subject_key.as_slice()
                    && entry.period() == observation.period
            });
            let same_resource = log.entries().iter().any(|entry| {
                entry.rule_id() == observation.rule_id
                    && entry.rule_version() == observation.rule_version
                    && entry.subject_key() == subject_key.as_slice()
                    && entry.period() == observation.period
                    && finding_scope_matches(observation.resource, entry)
            });
            if same_key && !same_resource {
                return Err(BackupIntakeError::AmbiguousResourceIdentity);
            }
        }
        let (coverage_class, reason_code, amount_basis) = match observation.monthly_savings_micros {
            Some(micros) => (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Gross { usd_micros: micros },
            ),
            None => (
                CoverageClass::NoCoverage,
                ReasonCode::FieldAbsent,
                AmountBasis::Absent,
            ),
        };
        let context = EvidenceContext::known(
            Eligibility::Eligible,
            &recovery_point_scope_id(observation.resource),
        )?;
        let input = ObservationInput {
            rule_id: observation.rule_id,
            rule_version: observation.rule_version,
            subject_key: &subject_key,
            evidence_source: observation.evidence_source,
            evidence_reference: observation.evidence_reference,
            period: observation.period,
            context,
            coverage_class,
            reason_code,
            observed_at_ms: observation.observed_at_ms,
            confidence_permille: 1000,
            amount_basis,
        };
        Ok(self.log.borrow_mut().record_observation(input)?)
    }

    /// Publish or replace the section for this observation using only
    /// arena-stable references. The section carries exactly the findings for
    /// this rule and resource: the filter binds rule id, version, subject
    /// key and the full-identity scope across every retained provenance, so
    /// a sibling rule's finding or a same-id finding from another account,
    /// region or kind is never published.
    fn publish_section<'a>(
        &'a self,
        builder: &mut ViewBuilder<'a>,
        observation: BackupObservation<'_>,
        section_id: &str,
    ) -> Result<(), BackupIntakeError> {
        let subject_key = recovery_point_subject_key(observation.resource);
        // Match the ledger first (immutable borrow), then mirror every
        // matching entry (mutable borrow), then take stable references from
        // the arena: no borrow spans a ledger access after mirroring, so the
        // arena's own storage is the only source of stable references.
        let matched: Vec<Finding> = {
            let log = self.log.borrow();
            let entries = log.entries();
            let mut matched = Vec::new();
            matched
                .try_reserve_exact(entries.len())
                .map_err(|_| BackupIntakeError::Capacity { limit: ARENA_LIMIT })?;
            for entry in entries {
                if entry.rule_id() == observation.rule_id
                    && entry.rule_version() == observation.rule_version
                    && entry.subject_key() == subject_key.as_slice()
                    && entry.period() == observation.period
                    && finding_scope_matches(observation.resource, entry)
                {
                    if entry.provenance().iter().any(|provenance| {
                        !scope_matches(observation.resource, provenance.context())
                    }) {
                        return Err(BackupIntakeError::AmbiguousResourceIdentity);
                    }
                    matched.push(*entry);
                }
            }
            matched
        };
        let stable_key = self.intern_key(observation.resource)?;
        let stable_source = self.intern_source(observation.evidence_source)?;
        let stable_section_id = self.intern_id(section_id)?;
        let mut refs: Vec<&'a Finding> = Vec::new();
        refs.try_reserve_exact(matched.len())
            .map_err(|_| BackupIntakeError::Capacity { limit: ARENA_LIMIT })?;
        for entry in &matched {
            refs.push(self.mirror_finding(entry)?);
        }
        let coverage = [ResourceCoverageEvidence::new(
            stable_key,
            Eligibility::Eligible,
            true,
            stable_source,
        )];
        let links = [(stable_key, stable_source)];
        let bindings: Vec<FindingResourceBinding<'a>> = refs
            .iter()
            .map(|finding| FindingResourceBinding::new(finding, stable_key))
            .collect();
        let input = section_input(
            observation.observed_at_ms,
            stable_section_id,
            &refs,
            &coverage,
            &links,
        );
        if builder.section(section_id).is_some() {
            builder.replace_section_with_finding_resources(input, &bindings)?;
        } else {
            builder.add_section_with_finding_resources(input, &bindings)?;
        }
        Ok(())
    }
}

/// Fully construct the section payload before any builder mutation, binding
/// only arena-stable data.
fn section_input<'a, 'input>(
    observed_at_ms: u64,
    section_id: &'a str,
    findings: &'input [&'a Finding],
    coverage: &'input [ResourceCoverageEvidence<'a>],
    links: &'input [(&'a ResourceKey, &'a [u8])],
) -> SectionInput<'a, 'input> {
    SectionInput {
        id: section_id,
        status: SectionStatus::Complete,
        findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: links,
        scope_explanations: &[],
        observed_at_ms,
    }
}

/// Projection error for savings construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BackupProjectionError {
    #[error("current section is not published; no recommendation is current")]
    SectionNotCurrent,
    #[error("finding carries no priced amount; no savings claim is made")]
    NoPricedAmount,
    #[error("current section carries no finding for the bound identity")]
    IdentityNotBound,
    #[error("savings amount text allocation failed")]
    Allocation,
    #[error("savings decimal formatting invariant failed")]
    DecimalInvariant,
}

/// The exact identity a projection serves: one rule for one subject at one
/// period. Sections and recommendations bind to this identity, never to an
/// arbitrary first finding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupFindingIdentity<'a> {
    pub rule_id: &'a [u8],
    pub rule_version: &'a [u8],
    pub resource: &'a ResourceKey,
    pub period: u64,
}

impl BackupFindingIdentity<'_> {
    /// The ledger's stable digest for this identity and evidence source.
    pub fn stable_digest_of(&self, evidence_source: &[u8]) -> Result<[u8; 32], FactError> {
        stable_digest(
            self.rule_id,
            self.rule_version,
            &recovery_point_subject_key(self.resource),
            evidence_source,
        )
    }

    fn matches(&self, finding: &Finding) -> bool {
        finding.rule_id() == self.rule_id
            && finding.rule_version() == self.rule_version
            && finding.period() == self.period
            && finding.subject_key() == recovery_point_subject_key(self.resource)
            && finding_scope_matches(self.resource, finding)
            && finding.envelope().context().eligibility() == Eligibility::Eligible
    }
}

/// Savings recommendation built only from the CURRENT published section for
/// exactly one bound identity. The section is located by id and filtered to
/// the finding matching the identity (rule, version, subject, full-identity
/// scope, eligible context, period); no arbitrary first finding is ever
/// selected and no historical finding is ever used. Returns
/// [`BackupProjectionError::SectionNotCurrent`] when the section is not
/// currently published and [`BackupProjectionError::IdentityNotBound`] when
/// it exists but carries no finding for exactly this identity. The generic
/// CSV matcher also searches history, so callers must treat these errors as
/// "no current claim".
///
/// `amount_buffer` receives the bounded decimal amount text; the caller owns
/// it so the returned [`SavingsRecommendationInput`] borrows it without
/// tying that lifetime to the builder. Pass a fresh buffer per call.
pub fn current_savings_recommendation<'a>(
    builder: &ViewBuilder<'a>,
    identity: &BackupFindingIdentity<'_>,
    section_id: &str,
    amount_buffer: &'a mut String,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<SavingsRecommendationInput<'a>, BackupProjectionError> {
    let section = builder
        .section(section_id)
        .filter(|section| section.status() == SectionStatus::Complete)
        .ok_or(BackupProjectionError::SectionNotCurrent)?;
    let finding = *section
        .findings()
        .iter()
        .find(|view| identity.matches(view.finding()))
        .ok_or(BackupProjectionError::IdentityNotBound)?;
    let amount =
        priced_amount_micros(finding.finding()).ok_or(BackupProjectionError::NoPricedAmount)?;
    write_decimal(amount_buffer, amount)?;
    SavingsRecommendationInput::new(
        finding,
        Some(amount_buffer.as_str()),
        currency,
        billing_period,
    )
    .map_err(|_| BackupProjectionError::NoPricedAmount)
}

/// Extract a priced amount only from a fully assessed finding: fresh
/// coverage, no review reason, eligible, known scope, gross basis.
fn priced_amount_micros(finding: &Finding) -> Option<u64> {
    let envelope = finding.envelope();
    let eligible = envelope.context().eligibility() == Eligibility::Eligible;
    let known_scope = matches!(envelope.context().scope(), ResourceScope::Known(_));
    if envelope.coverage_class() != CoverageClass::Fresh
        || envelope.reason_code() != ReasonCode::None
        || !eligible
        || !known_scope
    {
        return None;
    }
    match envelope.amount_basis() {
        AmountBasis::Gross { usd_micros } => Some(usd_micros),
        _ => None,
    }
}

/// Render monthly USD micros as exact decimal USD, omitting insignificant
/// trailing fractional zeroes. The largest `u64` input needs 26 bytes.
fn write_decimal(text: &mut String, value: u64) -> Result<(), BackupProjectionError> {
    const MICROS_PER_USD: u64 = 1_000_000;
    const MAX_DIGITS: usize = 20;
    text.clear();
    let capacity = MAX_DIGITS
        .checked_add(7)
        .ok_or(BackupProjectionError::DecimalInvariant)?;
    text.try_reserve_exact(capacity)
        .map_err(|_| BackupProjectionError::Allocation)?;
    let whole = value
        .checked_div(MICROS_PER_USD)
        .ok_or(BackupProjectionError::DecimalInvariant)?;
    let fractional = value
        .checked_rem(MICROS_PER_USD)
        .ok_or(BackupProjectionError::DecimalInvariant)?;
    write_integer_decimal(text, whole)?;
    if fractional == 0 {
        return Ok(());
    }
    text.push('.');
    let mut divisor = 100_000;
    while divisor > 0 {
        let scaled = fractional
            .checked_div(divisor)
            .ok_or(BackupProjectionError::DecimalInvariant)?;
        let digit = u32::try_from(
            scaled
                .checked_rem(10)
                .ok_or(BackupProjectionError::DecimalInvariant)?,
        )
        .map_err(|_| BackupProjectionError::DecimalInvariant)?;
        let character = char::from_digit(digit, 10).ok_or(BackupProjectionError::DecimalInvariant)?;
        text.push(character);
        divisor = divisor
            .checked_div(10)
            .ok_or(BackupProjectionError::DecimalInvariant)?;
    }
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    Ok(())
}

fn write_integer_decimal(text: &mut String, value: u64) -> Result<(), BackupProjectionError> {
    const MAX_DIGITS: usize = 20;
    let mut reversed = [0u8; MAX_DIGITS];
    let mut len = 0usize;
    let mut remaining = value;
    while remaining > 0 {
        let digit = u8::try_from(
            remaining
                .checked_rem(10)
                .ok_or(BackupProjectionError::DecimalInvariant)?,
        )
        .map_err(|_| BackupProjectionError::DecimalInvariant)?;
        let slot = reversed
            .get_mut(len)
            .ok_or(BackupProjectionError::DecimalInvariant)?;
        *slot = b'0'
            .checked_add(digit)
            .ok_or(BackupProjectionError::DecimalInvariant)?;
        len = len
            .checked_add(1)
            .ok_or(BackupProjectionError::DecimalInvariant)?;
        remaining = remaining
            .checked_div(10)
            .ok_or(BackupProjectionError::DecimalInvariant)?;
    }
    if len == 0 {
        text.push('0');
        return Ok(());
    }
    for byte in reversed.iter().take(len).rev() {
        let character = char::from_u32(u32::from(*byte))
            .ok_or(BackupProjectionError::DecimalInvariant)?;
        text.push(character);
    }
    Ok(())
}

/// Convenience constructor for a canonical [`ResourceKey`].
pub fn resource_key(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, InventoryError> {
    Ok(ResourceKey {
        account: inventory_core::inventory::AccountId::parse(account)?,
        region: inventory_core::inventory::Region::parse(region)?,
        kind: inventory_core::inventory::Kind::parse(kind)?,
        id: inventory_core::inventory::ResourceId::parse(id)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::inventory::ResourceKey;

    trait Must<T> {
        fn must(self, reason: &str) -> T;
    }

    trait MustErr<E> {
        fn must_err(self, reason: &str) -> E;
    }

    impl<T, E> MustErr<E> for Result<T, E> {
        fn must_err(self, reason: &str) -> E {
            assert!(self.is_err(), "{reason}");
            match self {
                Err(error) => error,
                Ok(_) => std::process::abort(),
            }
        }
    }

    impl<T, E> Must<T> for Result<T, E> {
        fn must(self, reason: &str) -> T {
            assert!(self.is_ok(), "{reason}");
            match self {
                Ok(value) => value,
                Err(_) => std::process::abort(),
            }
        }
    }

    fn key() -> ResourceKey {
        resource_key(
            "123456789012",
            "us-east-1",
            "AWS::Backup::RecoveryPoint",
            "rp-1",
        )
        .must("valid resource key")
    }

    fn observation<'a>(
        key: &'a ResourceKey,
        period: u64,
        observed_at_ms: u64,
        micros: Option<u64>,
    ) -> BackupObservation<'a> {
        BackupObservation {
            rule_id: BACKUP_RULE_ID,
            rule_version: BACKUP_RULE_VERSION,
            resource: key,
            evidence_source: b"backup:DescribeRecoveryPoint",
            evidence_reference: EvidenceReference::from_bytes([9; 32]),
            period,
            observed_at_ms,
            monthly_savings_micros: micros,
        }
    }

    #[test]
    fn subject_key_is_canonical_and_repeatable() {
        let key = key();
        let first = recovery_point_subject_key(&key);
        let second = recovery_point_subject_key(&key);
        assert_eq!(first, second);
        assert!(!first.is_empty());
    }

    #[test]
    fn write_decimal_is_bounded_ascii_without_stale_leak() {
        let mut buffer = String::new();
        write_decimal(&mut buffer, 0).must("zero");
        assert_eq!(buffer, "0");
        write_decimal(&mut buffer, 1_000_000).must("million");
        assert_eq!(buffer, "1000000");
        write_decimal(&mut buffer, u64::MAX).must("max");
        assert_eq!(buffer, "18446744073709551615");
        write_decimal(&mut buffer, 5).must("small after max");
        assert_eq!(buffer, "5");
    }

    #[test]
    fn interning_reuses_stable_references_within_one_borrow() {
        let intake = BackupIntake::new();
        let key = key();
        let first = intake.intern_key(&key).must("intern");
        let second = intake.intern_key(&key).must("intern");
        assert!(std::ptr::eq(first, second));
        let source = b"backup:DescribeRecoveryPoint".as_slice();
        let first_source = intake
            .intern_source(source)
            .must("intern source")
            .as_ptr();
        let second_source = intake
            .intern_source(source)
            .must("intern source")
            .as_ptr();
        assert_eq!(first_source, second_source);
    }

    #[test]
    fn mirror_reuses_unchanged_findings() {
        let intake = BackupIntake::new();
        let key = key();
        let mut builder = ViewBuilder::new();
        intake
            .record(
                &mut builder,
                observation(&key, 1, 1_000, Some(1_000)),
                "wbackup02.current",
            )
            .must("publish");
        let subject = recovery_point_subject_key(&key);
        let log = intake.log();
        let entry = log
            .entries()
            .iter()
            .find(|entry| entry.period() == 1 && entry.subject_key() == subject.as_slice())
            .must("ledger entry")
            .clone();
        let first = intake.mirror_finding(&entry).must("mirror");
        let second = intake.mirror_finding(&entry).must("mirror");
        assert!(std::ptr::eq(first, second));
    }

    #[test]
    fn capacity_fails_closed() {
        let mut probe = BackupIntake::new();
        probe.used.set(ARENA_LIMIT);
        let error = probe.intern_id("x").must_err("over budget");
        assert_eq!(error, BackupIntakeError::Capacity { limit: ARENA_LIMIT });
    }

    #[test]
    fn priced_amount_requires_full_assessment() {
        let key = key();
        let mut intake = BackupIntake::new();
        let mut builder = ViewBuilder::new();
        // Missing amount remains absent evidence, not a zero-cost claim.
        intake
            .record(
                &mut builder,
                observation(&key, 1, 1_000, None),
                "wbackup02.current",
            )
            .must("publish");
        let subject = recovery_point_subject_key(&key);
        let log = intake.log();
        let entry = log
            .entries()
            .iter()
            .find(|entry| entry.period() == 1 && entry.subject_key() == subject.as_slice())
            .must("ledger entry");
        assert_eq!(entry.envelope().amount_basis(), AmountBasis::Absent);
        assert_eq!(entry.envelope().coverage_class(), CoverageClass::NoCoverage);
        assert_eq!(entry.envelope().reason_code(), ReasonCode::FieldAbsent);
        assert_eq!(priced_amount_micros(entry), None);
    }
}
