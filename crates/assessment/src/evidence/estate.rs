use inventory_core::{
    catalog::{Catalog, CatalogError},
    record::{MAX_RECORD_BYTES, MapRef},
};
#[path = "estate/decision.rs"]
mod decision;
mod iam;
use decision::{EstateDecision, decide};
pub use iam::iam_edges;
use inventory_deployment::{Deployment, Evidence, EvidenceProvenance, Stored, needs_evidence};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

pub const MAX_ESTATE_ROWS: usize = 100_000;
pub const MAX_ESTATE_INPUT_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EstateRecord {
    pub account: String,
    pub region: String,
    pub kind: String,
    pub id: String,
    pub disposition: EstateDisposition,
    pub reason: EstateReason,
    pub exclusion: Option<&'static str>,
    pub evidence: EvidenceProvenance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstateDisposition {
    Deployed,
    Excluded,
    Unknown,
    Unreadable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstateReason {
    OwnerCreated,
    DefaultVpc,
    MainRouteTable,
    MissingVpcEvidence,
    MissingSecurityGroupEvidence,
    MissingRoleEvidence,
    MissingKmsAliasEvidence,
    AmbiguousVpcEvidence,
    IncompleteVpcEvidence,
    IncompleteResource,
    UnresolvedField,
    NoDeploymentRule,
    InvalidRecord,
    IncompleteEvidence,
    IdentityMismatch,
    RuleExcluded,
    MissingParentEvidence,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EstateReport {
    pub counts: EstateCounts,
    pub records: Vec<EstateRecord>,
}

record! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct EstateCounts {
        total: usize => const_take,
        deployed: usize => const_take,
        excluded: usize => const_take,
        unknown: usize => const_take,
        unreadable: usize => const_take,
    }
}

#[derive(Debug, thiserror::Error)]
pub enum EstateError {
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error(transparent)]
    Classification(#[from] inventory_deployment::ClassifyError),
    #[error("estate has {actual} rows; the limit is {max}")]
    TooManyRows { actual: usize, max: usize },
    #[error("record body has {actual} bytes; the per-record limit is {max}")]
    RecordTooLarge { actual: usize, max: usize },
    #[error("estate input exceeds the {max}-byte limit")]
    InputBytesExceeded { max: usize },
    #[error("classification input changed between passes")]
    InputChanged,
    #[error("could not reserve bounded estate evidence state")]
    AllocationFailed,
}

map_failure!(std::collections::TryReserveError => EstateError::AllocationFailed);

#[derive(Clone, Copy)]
enum EvidenceFamily {
    Vpc,
    SecurityGroup,
    Role,
    Alias,
}

#[derive(Default)]
struct IncompleteEvidence {
    vpc: bool,
    security_group: bool,
    role: bool,
    alias: bool,
}

impl IncompleteEvidence {
    fn mark_incomplete(&mut self, family: EvidenceFamily) {
        match family {
            EvidenceFamily::Vpc => self.vpc = true,
            EvidenceFamily::SecurityGroup => self.security_group = true,
            EvidenceFamily::Role => self.role = true,
            EvidenceFamily::Alias => self.alias = true,
        }
    }

    fn is_complete(&self, family: EvidenceFamily) -> bool {
        match family {
            EvidenceFamily::Vpc => !self.vpc,
            EvidenceFamily::SecurityGroup => !self.security_group,
            EvidenceFamily::Role => !self.role,
            EvidenceFamily::Alias => !self.alias,
        }
    }
}

fn mark_incomplete_owned(
    incomplete_evidence: &mut HashMap<String, HashMap<String, IncompleteEvidence>>,
    stored: &Stored<'_>,
    family: EvidenceFamily,
) -> Result<(), EstateError> {
    if !incomplete_evidence.contains_key(stored.account) {
        incomplete_evidence.try_reserve(1)?;
    }
    let regions = incomplete_evidence
        .entry(stored.account.to_owned())
        .or_default();
    if !regions.contains_key(stored.region) {
        regions.try_reserve(1)?;
    }
    regions
        .entry(stored.region.to_owned())
        .or_default()
        .mark_incomplete(family);
    Ok(())
}

fn evidence_family(kind: &str) -> Option<EvidenceFamily> {
    match kind {
        "AWS::EC2::VPC" => Some(EvidenceFamily::Vpc),
        "AWS::EC2::SecurityGroup" => Some(EvidenceFamily::SecurityGroup),
        "AWS::IAM::Role" => Some(EvidenceFamily::Role),
        "AWS::KMS::Alias" => Some(EvidenceFamily::Alias),
        _ => None,
    }
}

fn required_evidence_family(kind: &str) -> Option<EvidenceFamily> {
    match kind {
        "AWS::EC2::InternetGateway" | "AWS::EC2::RouteTable" => Some(EvidenceFamily::Vpc),
        "AWS::ApiOnly::Ec2SecurityGroupRule" => Some(EvidenceFamily::SecurityGroup),
        "AWS::IAM::RolePolicy" => Some(EvidenceFamily::Role),
        "AWS::KMS::Key" => Some(EvidenceFamily::Alias),
        _ => None,
    }
}

fn evidence_complete_for_owned(
    incomplete_evidence: &HashMap<String, HashMap<String, IncompleteEvidence>>,
    stored: &Stored<'_>,
) -> bool {
    if stored.kind == "AWS::EC2::VPC" {
        return true;
    }
    match required_evidence_family(stored.kind) {
        Some(family) => incomplete_evidence
            .get(stored.account)
            .and_then(|regions| regions.get(stored.region))
            .is_none_or(|incomplete| incomplete.is_complete(family)),
        None => !needs_evidence(stored.kind),
    }
}

struct ObservedInput {
    fingerprint: [u8; 32],
    family: Option<EvidenceFamily>,
    verified: bool,
    classified: bool,
    inconsistent: bool,
}

#[derive(Default)]
struct InputBudget {
    rows: usize,
    bytes: usize,
}

impl InputBudget {
    fn include(&mut self, stored: &Stored<'_>) -> Result<(), EstateError> {
        let rows = self.rows.checked_add(1).ok_or(EstateError::TooManyRows {
            actual: usize::MAX,
            max: MAX_ESTATE_ROWS,
        })?;
        if rows > MAX_ESTATE_ROWS {
            return Err(EstateError::TooManyRows {
                actual: rows,
                max: MAX_ESTATE_ROWS,
            });
        }
        if stored.record.len() > MAX_RECORD_BYTES {
            return Err(EstateError::RecordTooLarge {
                actual: stored.record.len(),
                max: MAX_RECORD_BYTES,
            });
        }
        let bytes = [
            stored.account.len(),
            stored.region.len(),
            stored.kind.len(),
            stored.id.len(),
            stored.record.len(),
        ]
        .into_iter()
        .try_fold(self.bytes, |total, length| total.checked_add(length))
        .filter(|&total| total <= MAX_ESTATE_INPUT_BYTES)
        .ok_or(EstateError::InputBytesExceeded {
            max: MAX_ESTATE_INPUT_BYTES,
        })?;
        self.rows = rows;
        self.bytes = bytes;
        Ok(())
    }
}

pub struct EstateClassifier {
    evidence: Evidence,
    extra: ExtraEvidence,
    incomplete_evidence: HashMap<String, HashMap<String, IncompleteEvidence>>,
    unreadable_evidence_rows: HashSet<[String; 4]>,
    observed: InputBudget,
    verified: InputBudget,
    classified: InputBudget,
    input_fingerprints: HashMap<[String; 4], ObservedInput>,
    input_verified: bool,
    input_failed: bool,
    rule: fn(
        Stored<'_>,
        Catalog<'_>,
        &Evidence,
    ) -> Result<Deployment, inventory_deployment::ClassifyError>,
}

#[derive(Clone, Default)]
pub struct ExtraEvidence {
    pub confirmed_kms: HashSet<[String; 4]>,
    pub assigned_roles: HashSet<[String; 4]>,
    pub inactive_task_definitions: HashSet<[String; 4]>,
}

impl EstateClassifier {
    pub fn mark_kms_confirmed(&mut self, identity: [String; 4]) {
        self.extra.confirmed_kms.insert(identity);
    }
    pub fn mark_role_assigned(&mut self, identity: [String; 4]) {
        self.extra.assigned_roles.insert(identity);
    }
    pub fn mark_task_definition_inactive(&mut self, identity: [String; 4]) {
        self.extra.inactive_task_definitions.insert(identity);
    }
}

impl Default for EstateClassifier {
    fn default() -> Self {
        Self::with_rule(inventory_deployment::classify)
    }
}

impl EstateClassifier {
    pub fn with_rule(
        rule: fn(
            Stored<'_>,
            Catalog<'_>,
            &Evidence,
        ) -> Result<Deployment, inventory_deployment::ClassifyError>,
    ) -> Self {
        Self {
            evidence: Evidence::default(),
            extra: ExtraEvidence::default(),
            incomplete_evidence: HashMap::new(),
            unreadable_evidence_rows: HashSet::new(),
            observed: InputBudget::default(),
            verified: InputBudget::default(),
            classified: InputBudget::default(),
            input_fingerprints: HashMap::new(),
            input_verified: false,
            input_failed: false,
            rule,
        }
    }

    pub fn observe(&mut self, stored: Stored<'_>, catalog: Catalog<'_>) -> Result<(), EstateError> {
        self.observe_within_bounds(&stored)?;
        self.input_verified = false;
        let identity = record_identity(&stored);
        let fingerprint: [u8; 32] = Sha256::digest(stored.record).into();
        if let Some(observed) = self.input_fingerprints.get_mut(&identity) {
            observed.inconsistent = true;
            observed.verified = false;
            self.mark_incomplete(&identity)?;
            self.mark_unreadable(identity.clone())?;
            return Ok(());
        }
        self.input_fingerprints.try_reserve(1)?;
        self.input_fingerprints.insert(
            identity.clone(),
            ObservedInput {
                fingerprint,
                family: evidence_family(stored.kind),
                verified: false,
                classified: false,
                inconsistent: false,
            },
        );
        if !Evidence::observes(stored.kind) {
            return Ok(());
        }
        let observation_failed = self.evidence.observe(stored, catalog).is_err();
        if observation_failed {
            self.mark_unreadable(identity.clone())?;
            self.mark_incomplete(&identity)?;
        }
        let incomplete_role = stored.kind == "AWS::IAM::Role"
            && (self.rule)(stored, catalog, &self.evidence).is_err();
        if (observation_failed || incomplete_role)
            && let Some(family) = evidence_family(stored.kind)
        {
            mark_incomplete_owned(&mut self.incomplete_evidence, &stored, family)?;
        }
        Ok(())
    }

    fn observe_within_bounds(&mut self, stored: &Stored<'_>) -> Result<(), EstateError> {
        self.observed.include(stored)
    }

    pub fn verify_classification_input(&mut self, stored: Stored<'_>) -> Result<(), EstateError> {
        self.verified.include(&stored)?;
        let identity = record_identity(&stored);
        let duplicate = self
            .input_fingerprints
            .get(&identity)
            .is_some_and(|observed| observed.verified);
        let fingerprint: [u8; 32] = Sha256::digest(stored.record).into();
        let consistent = match self.input_fingerprints.get_mut(&identity) {
            Some(observed) => {
                observed.inconsistent |= duplicate || observed.fingerprint != fingerprint;
                observed.verified = true;
                !observed.inconsistent
            }
            None => {
                self.input_fingerprints.try_reserve(1)?;
                self.input_fingerprints.insert(
                    identity.clone(),
                    ObservedInput {
                        fingerprint,
                        family: evidence_family(stored.kind),
                        verified: true,
                        classified: false,
                        inconsistent: true,
                    },
                );
                false
            }
        };
        if !consistent {
            self.mark_incomplete(&identity)?;
            self.mark_unreadable(identity)?;
        }
        Ok(())
    }

    pub fn finish_input_verification(&mut self) -> Result<(), EstateError> {
        let complete_passes = self.verified.rows == self.observed.rows
            && self.verified.bytes == self.observed.bytes
            && self.input_fingerprints.len() == self.observed.rows
            && self.input_fingerprints.values().all(|observed| {
                observed.verified && !observed.classified && !observed.inconsistent
            });
        if !complete_passes {
            self.input_failed = true;
            return Err(EstateError::InputChanged);
        }
        self.input_verified = true;
        Ok(())
    }

    pub fn finish_classification(&self) -> Result<(), EstateError> {
        let complete = !self.input_failed
            && self.input_verified
            && self.classified.rows == self.observed.rows
            && self.classified.bytes == self.observed.bytes
            && self.input_fingerprints.len() == self.observed.rows
            && self
                .input_fingerprints
                .values()
                .all(|observed| observed.classified);
        if complete {
            Ok(())
        } else {
            Err(EstateError::InputChanged)
        }
    }

    fn mark_incomplete(&mut self, identity: &[String; 4]) -> Result<(), EstateError> {
        if let Some(family) = self
            .input_fingerprints
            .get(identity)
            .and_then(|input| input.family)
        {
            let [account, region, kind, id] = identity;
            let stored = Stored {
                account,
                region,
                kind,
                id,
                record: &[],
            };
            mark_incomplete_owned(&mut self.incomplete_evidence, &stored, family)?;
        }
        Ok(())
    }

    fn mark_unreadable(&mut self, identity: [String; 4]) -> Result<(), EstateError> {
        self.unreadable_evidence_rows.try_reserve(1)?;
        self.unreadable_evidence_rows.insert(identity);
        Ok(())
    }

    #[must_use]
    pub fn row_count(&self) -> usize {
        self.observed.rows
    }

    #[must_use]
    pub fn input_bytes(&self) -> usize {
        self.observed.bytes
    }

    #[must_use]
    pub fn evidence(&self) -> &Evidence {
        &self.evidence
    }

    pub fn classify(
        &mut self,
        stored: Stored<'_>,
        catalog: Catalog<'_>,
    ) -> Result<EstateRecord, EstateError> {
        self.classified.include(&stored)?;
        let identity = record_identity(&stored);
        let fingerprint: [u8; 32] = Sha256::digest(stored.record).into();
        let input_matches = self.input_verified
            && !self.input_failed
            && self
                .input_fingerprints
                .get(&identity)
                .is_some_and(|observed| {
                    observed.verified
                        && !observed.classified
                        && !observed.inconsistent
                        && observed.fingerprint == fingerprint
                });
        if !input_matches {
            return Err(EstateError::InputChanged);
        }
        if let Some(observed) = self.input_fingerprints.get_mut(&identity) {
            observed.classified = true;
        }
        let unreadable_evidence_row =
            Evidence::observes(stored.kind) && self.unreadable_evidence_rows.contains(&identity);
        let (classified, row_readable) = if unreadable_evidence_row {
            (EstateDecision::Unreadable, false)
        } else {
            classify_row_with_rule(&stored, &catalog, &self.evidence, self.rule)
        };
        let evidence_complete =
            self.input_verified && evidence_complete_for_owned(&self.incomplete_evidence, &stored);
        let evidence = self.evidence.provenance(stored, catalog);
        let inner_row_readable =
            row_readable && MapRef::from_bytes(stored.record).is_ok() && !evidence.unresolved_field;
        let requires_evidence = needs_evidence(stored.kind);
        let decision = decide(
            classified,
            inner_row_readable,
            evidence_complete,
            requires_evidence,
            evidence.ambiguous,
        );
        let decision = self.extra_evidence_decision(&stored, decision);
        Ok(EstateRecord {
            account: stored.account.to_owned(),
            region: stored.region.to_owned(),
            kind: stored.kind.to_owned(),
            id: stored.id.to_owned(),
            disposition: estate_disposition(decision),
            reason: reason(stored.kind, decision, evidence_complete, &evidence),
            exclusion: (decision == EstateDecision::Excluded)
                .then(|| inventory_deployment::record_exclusion_reason(&stored, catalog))
                .transpose()?
                .flatten(),
            evidence,
        })
    }
}

impl EstateClassifier {
    fn extra_evidence_decision(&self, stored: &Stored<'_>, mut decision: EstateDecision) -> EstateDecision {
        let identity = record_identity(stored);
        if decision == EstateDecision::Unknown && stored.kind == "AWS::KMS::Key" && self.extra.confirmed_kms.contains(&identity) {
            return EstateDecision::Deployed;
        }
        if decision == EstateDecision::Excluded && stored.kind == "AWS::IAM::Role" && self.extra.assigned_roles.contains(&identity) {
            return EstateDecision::Deployed;
        }
        if decision == EstateDecision::Deployed && stored.kind == "AWS::ECS::TaskDefinition" && self.extra.inactive_task_definitions.contains(&identity) {
            return EstateDecision::Excluded;
        }
        decision
    }
}

fn record_identity(stored: &Stored<'_>) -> [String; 4] {
    [stored.account, stored.region, stored.kind, stored.id].map(str::to_owned)
}

fn estate_disposition(decision: EstateDecision) -> EstateDisposition {
    match decision {
        EstateDecision::Deployed => EstateDisposition::Deployed,
        EstateDecision::Excluded => EstateDisposition::Excluded,
        EstateDecision::Unknown => EstateDisposition::Unknown,
        EstateDecision::Unreadable => EstateDisposition::Unreadable,
    }
}

fn classify_row_with_rule(
    stored: &Stored<'_>,
    catalog: &Catalog<'_>,
    evidence: &Evidence,
    rule: fn(
        Stored<'_>,
        Catalog<'_>,
        &Evidence,
    ) -> Result<Deployment, inventory_deployment::ClassifyError>,
) -> (EstateDecision, bool) {
    match rule(*stored, *catalog, evidence) {
        Ok(Deployment::Deployed) => (EstateDecision::Deployed, true),
        Ok(Deployment::Excluded) => (EstateDecision::Excluded, true),
        Ok(Deployment::Unclassified) => (EstateDecision::Unknown, true),
        Err(_) => (EstateDecision::Unreadable, false),
    }
}

pub fn classify_estate(
    rows: &[Stored<'_>],
    catalog_bytes: &[u8],
) -> Result<EstateCounts, EstateError> {
    validate_bounds(rows)?;
    let catalog = Catalog::borrow(catalog_bytes)?;
    let mut classifier = observed_estate(rows, &catalog)?;
    let mut counts = EstateCounts {
        total: rows.len(),
        ..EstateCounts::default()
    };
    for stored in rows.iter().copied() {
        match classifier.classify(stored, catalog)?.disposition {
            EstateDisposition::Deployed => counts.deployed = counts.deployed.saturating_add(1),
            EstateDisposition::Excluded => counts.excluded = counts.excluded.saturating_add(1),
            EstateDisposition::Unknown => counts.unknown = counts.unknown.saturating_add(1),
            EstateDisposition::Unreadable => {
                counts.unreadable = counts.unreadable.saturating_add(1)
            }
        }
    }
    classifier.finish_classification()?;
    Ok(counts)
}

pub fn classify_estate_report(
    rows: &[Stored<'_>],
    catalog_bytes: &[u8],
) -> Result<EstateReport, EstateError> {
    validate_bounds(rows)?;
    let catalog = Catalog::borrow(catalog_bytes)?;
    let mut classifier = observed_estate(rows, &catalog)?;
    let mut counts = EstateCounts {
        total: rows.len(),
        ..EstateCounts::default()
    };
    let mut records = crate::try_vec_exact(rows.len(), EstateError::AllocationFailed)?;
    for stored in rows.iter().copied() {
        let record = classifier.classify(stored, catalog)?;
        let bucket = match record.disposition {
            EstateDisposition::Deployed => &mut counts.deployed,
            EstateDisposition::Excluded => &mut counts.excluded,
            EstateDisposition::Unknown => &mut counts.unknown,
            EstateDisposition::Unreadable => &mut counts.unreadable,
        };
        *bucket = bucket.saturating_add(1);
        records.push(record);
    }
    classifier.finish_classification()?;
    Ok(EstateReport { counts, records })
}

fn observed_estate(
    rows: &[Stored<'_>],
    catalog: &Catalog<'_>,
) -> Result<EstateClassifier, EstateError> {
    let mut classifier = EstateClassifier::default();
    for stored in rows.iter().copied() {
        classifier.observe(stored, *catalog)?;
    }
    for stored in rows.iter().copied() {
        classifier.verify_classification_input(stored)?;
    }
    classifier.finish_input_verification()?;
    Ok(classifier)
}

fn reason(
    kind: &str,
    decision: EstateDecision,
    evidence_complete: bool,
    evidence: &EvidenceProvenance,
) -> EstateReason {
    if evidence.unresolved_field {
        return EstateReason::UnresolvedField;
    }
    if matches!(decision, EstateDecision::Unreadable) {
        return if !evidence_complete {
            EstateReason::IncompleteEvidence
        } else {
            EstateReason::InvalidRecord
        };
    }
    if evidence.ambiguous {
        return EstateReason::AmbiguousVpcEvidence;
    }
    if evidence.incomplete_vpc {
        return EstateReason::IncompleteVpcEvidence;
    }
    if evidence.incomplete_resource {
        return EstateReason::IncompleteResource;
    }
    if evidence.default_vpc || evidence.main_route_table {
        return if evidence.main_route_table {
            EstateReason::MainRouteTable
        } else {
            EstateReason::DefaultVpc
        };
    }
    if !needs_evidence(kind) && decision == EstateDecision::Unknown {
        return EstateReason::NoDeploymentRule;
    }
    if evidence.missing {
        return match evidence.family {
            Some(inventory_deployment::EvidenceFamily::SecurityGroup) => {
                EstateReason::MissingSecurityGroupEvidence
            }
            Some(inventory_deployment::EvidenceFamily::Role) => EstateReason::MissingRoleEvidence,
            Some(inventory_deployment::EvidenceFamily::KmsAlias) => {
                EstateReason::MissingKmsAliasEvidence
            }
            Some(inventory_deployment::EvidenceFamily::Vpc) | None => {
                EstateReason::MissingVpcEvidence
            }
        };
    }
    if decision == EstateDecision::Unknown {
        return EstateReason::IdentityMismatch;
    }
    if decision == EstateDecision::Excluded {
        return EstateReason::RuleExcluded;
    }
    if decision == EstateDecision::Unknown
        && matches!(kind, "AWS::Lambda::Version" | "AWS::Lambda::Alias")
    {
        return EstateReason::MissingParentEvidence;
    }
    if !evidence_complete {
        return EstateReason::IncompleteEvidence;
    }
    EstateReason::OwnerCreated
}

fn validate_bounds(rows: &[Stored<'_>]) -> Result<(), EstateError> {
    if rows.len() > MAX_ESTATE_ROWS {
        return Err(EstateError::TooManyRows {
            actual: rows.len(),
            max: MAX_ESTATE_ROWS,
        });
    }
    let mut record_bytes = 0usize;
    for stored in rows {
        record_bytes = record_bytes
            .checked_add(stored.account.len())
            .and_then(|bytes| bytes.checked_add(stored.region.len()))
            .and_then(|bytes| bytes.checked_add(stored.kind.len()))
            .and_then(|bytes| bytes.checked_add(stored.id.len()))
            .filter(|&bytes| bytes <= MAX_ESTATE_INPUT_BYTES)
            .ok_or(EstateError::InputBytesExceeded {
                max: MAX_ESTATE_INPUT_BYTES,
            })?;
        if stored.record.len() > MAX_RECORD_BYTES {
            return Err(EstateError::RecordTooLarge {
                actual: stored.record.len(),
                max: MAX_RECORD_BYTES,
            });
        }
        record_bytes = record_bytes
            .checked_add(stored.record.len())
            .filter(|&bytes| bytes <= MAX_ESTATE_INPUT_BYTES)
            .ok_or(EstateError::InputBytesExceeded {
                max: MAX_ESTATE_INPUT_BYTES,
            })?;
    }
    Ok(())
}
