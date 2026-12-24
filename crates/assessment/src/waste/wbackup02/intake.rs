use inventory_core::inventory::{InventoryError, ResourceKey};

use super::{BackupPolicy, CheckId, Classification, RecoveryPointEvidence, classify};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, ObservationInput, ReasonCode, ResourceScope, stable_digest,
};
use crate::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use crate::report::csv::savings::{BillingPeriod, SavingsRecommendationInput};
use crate::waste::wbackup01::{EconomicEffect, NoEconomicClaimReason};

use std::cell::{Cell, Ref, RefCell};
use std::collections::TryReserveError;
use std::sync::OnceLock;

pub const ARENA_LIMIT: usize = crate::evidence::view::MAX_FINDINGS;

pub fn recovery_point_subject_key(resource: &ResourceKey) -> Vec<u8> {
    resource.id.as_str().as_bytes().to_vec()
}

pub fn recovery_point_scope_id(resource: &ResourceKey) -> [u8; 32] {
    *resource.digest().as_bytes()
}

fn scope_matches(resource: &ResourceKey, context: &EvidenceContext) -> bool {
    match context.scope() {
        ResourceScope::Known(id) => id.as_bytes() == recovery_point_scope_id(resource),
        ResourceScope::Unknown => false,
    }
}

fn finding_scope_matches(resource: &ResourceKey, finding: &Finding) -> bool {
    scope_matches(resource, &finding.envelope().context())
        && finding
            .provenance()
            .iter()
            .all(|provenance| scope_matches(resource, provenance.context()))
}

pub const BACKUP_RULE_ID: &[u8] = b"wbackup02.expired_recovery_point";
pub const REDUNDANT_BACKUP_RULE_ID: &[u8] = b"wbackup02.redundant_cross_region_copy";
pub const BACKUP_RULE_VERSION: &[u8] = b"1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupIntakeResult<'resource> {
    intake_outcome: BackupIntakeOutcome,
    check: CheckId,
    classification: Classification,
    evidence: RecoveryPointEvidence,
    resource: &'resource ResourceKey,
    period: u64,
    economic_effect: EconomicEffect,
}

impl<'resource> BackupIntakeResult<'resource> {
    pub fn intake_outcome(&self) -> BackupIntakeOutcome {
        self.intake_outcome
    }

    pub fn check(&self) -> CheckId {
        self.check
    }

    pub fn classification(&self) -> Classification {
        self.classification
    }

    pub fn evidence(&self) -> &RecoveryPointEvidence {
        &self.evidence
    }

    pub fn resource(&self) -> &'resource ResourceKey {
        self.resource
    }

    pub fn period(&self) -> u64 {
        self.period
    }

    pub fn economic_effect(&self) -> EconomicEffect {
        self.economic_effect
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BackupObservation<'a> {
    rule_id: &'a [u8],
    rule_version: &'a [u8],
    resource: &'a ResourceKey,
    evidence_source: &'a [u8],
    evidence_reference: EvidenceReference,
    period: u64,
    observed_at_ms: u64,
}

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
}

pub struct ClassifiedRecord<'input, 'resource> {
    pub check: CheckId,
    pub evidence: RecoveryPointEvidence,
    pub policy: BackupPolicy,
    pub resource: &'resource ResourceKey,
    pub evidence_source: &'input [u8],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
    pub section_id: &'input str,
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupIntakeOutcome {
    Published,
    Duplicate,
    Replaced,
    NotPublished,
}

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

    pub fn record_classified<'a, 'resource>(
        &'a self,
        builder: &mut ViewBuilder<'a>,
        record: ClassifiedRecord<'_, 'resource>,
    ) -> Result<BackupIntakeResult<'resource>, BackupIntakeError> {
        let ClassifiedRecord {
            check,
            evidence,
            policy,
            resource,
            evidence_source,
            evidence_reference,
            period,
            observed_at_ms,
            section_id,
        } = record;
        let identity_mismatch = evidence.subject != *resource;
        let classification = if identity_mismatch {
            Classification::NotAssessed(super::NotAssessedReason::ResourceIdentityMismatch)
        } else {
            classify(check, &evidence, policy)
        };
        if !matches!(classification, Classification::Finding) {
            self.retire_current_section(builder, section_id)?;
            return Ok(BackupIntakeResult {
                intake_outcome: BackupIntakeOutcome::NotPublished,
                check,
                classification,
                evidence,
                resource,
                period,
                economic_effect: EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::HygieneOnly,
                ),
            });
        }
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
            economic_effect: EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly),
        })
    }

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
        let coverage_class = CoverageClass::Fresh;
        let reason_code = ReasonCode::None;
        let amount_basis = AmountBasis::Uncertain { usd_micros: 0 };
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

    fn publish_section<'a>(
        &'a self,
        builder: &mut ViewBuilder<'a>,
        observation: BackupObservation<'_>,
        section_id: &str,
    ) -> Result<(), BackupIntakeError> {
        let subject_key = recovery_point_subject_key(observation.resource);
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

fn section_input<'a, 'input>(
    observed_at_ms: u64,
    section_id: &'a str,
    findings: &'input [&'a Finding],
    coverage: &'input [ResourceCoverageEvidence<'a>],
    links: &'input [(&'a ResourceKey, &'a [u8])],
) -> SectionInput<'a, 'input> {
    SectionInput {
        id: section_id,
        status: SectionStatus::Partial,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BackupProjectionError {
    #[error("current section is not published; no recommendation is current")]
    SectionNotCurrent,
    #[error("current section carries no finding for the bound identity")]
    IdentityNotBound,
    #[error("savings amount text allocation failed")]
    Allocation,
    #[error("savings decimal formatting invariant failed")]
    DecimalInvariant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupFindingIdentity<'a> {
    pub rule_id: &'a [u8],
    pub rule_version: &'a [u8],
    pub resource: &'a ResourceKey,
    pub period: u64,
}

impl BackupFindingIdentity<'_> {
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

pub fn current_savings_recommendation<'a>(
    builder: &ViewBuilder<'a>,
    identity: &BackupFindingIdentity<'_>,
    section_id: &str,
    _amount_buffer: &'a mut String,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<SavingsRecommendationInput<'a>, BackupProjectionError> {
    let section = builder
        .section(section_id)
        .filter(|section| section.status() == SectionStatus::Partial)
        .ok_or(BackupProjectionError::SectionNotCurrent)?;
    let finding = *section
        .findings()
        .iter()
        .find(|view| identity.matches(view.finding()))
        .ok_or(BackupProjectionError::IdentityNotBound)?;
    SavingsRecommendationInput::new(finding, None, currency, billing_period)
        .map_err(|_| BackupProjectionError::IdentityNotBound)
}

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
    ) -> BackupObservation<'a> {
        BackupObservation {
            rule_id: BACKUP_RULE_ID,
            rule_version: BACKUP_RULE_VERSION,
            resource: key,
            evidence_source: b"backup:DescribeRecoveryPoint",
            evidence_reference: EvidenceReference::from_bytes([9; 32]),
            period,
            observed_at_ms,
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
    fn interning_reuses_stable_references_within_one_borrow() {
        let intake = BackupIntake::new();
        let key = key();
        let first = intake.intern_key(&key).must("intern");
        let second = intake.intern_key(&key).must("intern");
        assert!(std::ptr::eq(first, second));
        let source = b"backup:DescribeRecoveryPoint".as_slice();
        let first_source = intake.intern_source(source).must("intern source").as_ptr();
        let second_source = intake.intern_source(source).must("intern source").as_ptr();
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
                observation(&key, 1, 1_000),
                "wbackup02.current",
            )
            .must("publish");
        let subject = recovery_point_subject_key(&key);
        let log = intake.log();
        let entry = match log
            .entries()
            .iter()
            .find(|entry| entry.period() == 1 && entry.subject_key() == subject.as_slice())
        {
            Some(entry) => entry.clone(),
            None => std::process::abort(),
        };
        let first = intake.mirror_finding(&entry).must("mirror");
        let second = intake.mirror_finding(&entry).must("mirror");
        assert!(std::ptr::eq(first, second));
    }

    #[test]
    fn capacity_fails_closed() {
        let probe = BackupIntake::new();
        probe.used.set(ARENA_LIMIT);
        let error = probe.intern_id("x").must_err("over budget");
        assert_eq!(error, BackupIntakeError::Capacity { limit: ARENA_LIMIT });
    }

    fn priced_amount_micros(entry: &Finding) -> Option<u64> {
        match entry.envelope().amount_basis() {
            AmountBasis::Uncertain { .. } => None,
            AmountBasis::Absent | AmountBasis::KnownZero | AmountBasis::Incremental { .. } => None,
            AmountBasis::Gross { usd_micros } => Some(usd_micros),
        }
    }

    #[test]
    fn backup_findings_are_always_unpriced() {
        let key = key();
        let intake = BackupIntake::new();
        let mut builder = ViewBuilder::new();
        intake
            .record(
                &mut builder,
                observation(&key, 1, 1_000),
                "wbackup02.current",
            )
            .must("publish");
        let subject = recovery_point_subject_key(&key);
        let log = intake.log();
        let entry = log
            .entries()
            .iter()
            .find(|entry| entry.period() == 1 && entry.subject_key() == subject.as_slice())
            .unwrap_or_else(|| std::process::abort());
        assert_eq!(
            entry.envelope().amount_basis(),
            AmountBasis::Uncertain { usd_micros: 0 }
        );
        assert_eq!(entry.envelope().coverage_class(), CoverageClass::Fresh);
        assert_eq!(entry.envelope().reason_code(), ReasonCode::None);
        assert_eq!(priced_amount_micros(entry), None);
    }
}
