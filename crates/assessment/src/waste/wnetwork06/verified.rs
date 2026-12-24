use super::{
    AwsSource, DependencyScope, NetworkEvidence, NetworkKind, NetworkObservation, NetworkPrice,
    NetworkSignal, PolicyId, PriceProvenance, RegionId, SubjectId, UnpricedReason, assess,
    decision,
};
use crate::evidence::e05::{self, Estimate};
use crate::evidence::edge::{
    NeighborhoodAssessment, NeighborhoodDecision, ReferenceState, ScopeState,
};
#[cfg(not(inventory_verus))]
use crate::finance::bill::{
    BillCalculationStatus, BillEvidenceQualification, BillReconciliation, BillSourceIdentity,
};
#[cfg(not(inventory_verus))]
use crate::finance::cur2_adapter::Cur2Line;
use crate::ops::instant::parse_utc;
use crate::prices::p01::{Money, PriceError, Rate, Unit, UsageQuantity, price_quantity};
use crate::prices::p02::PriceIndex;
use crate::prices::quote::{ItemPricingError, ItemRateQuery, price_item_quantity};
use crate::snapshot::s05::{ReferenceOutcome, Resolution, ResolutionStatus};
use inventory_core::inventory::{Observation, ResourceKey, ScopeOutcome};
use thiserror::Error;

pub const ROUTE53_PRICE_SERVICE: &str = "AmazonRoute53";

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum VerifiedNetworkError {
    #[error("Route53 dependency, usage, price, or policy identities do not match")]
    IdentityMismatch,
    #[error("the typed usage record has no trusted billed-hours producer")]
    UnverifiedQuantity,
    #[error("the billing source has no manifest-verified row lineage")]
    UntrustedBillingSource,
    #[error("the selected AwsPriceList rate could not price the quantity: {0}")]
    Pricing(#[from] ItemPricingError),
    #[error("the verified rate could not reprice the actual usage: {0}")]
    Price(#[from] PriceError),
    #[error("the savings boundary rejected the verified recommendation: {0}")]
    Savings(#[from] e05::AssessmentError),
}

#[derive(Clone, Copy, Debug)]
pub struct VerifiedRoute53Dependency<'a> {
    resource: &'a ResourceKey,
    policy_id: PolicyId,
    signal: NeighborhoodDecision,
    scope_state: ScopeState,
    scope_outcome: ScopeOutcome,
}

impl<'a> VerifiedRoute53Dependency<'a> {
    pub fn from_assessment(
        resource: &'a ResourceKey,
        assessment: &NeighborhoodAssessment<'_, '_, '_, '_>,
    ) -> Result<Self, VerifiedNetworkError> {
        let identity = assessment.identity;
        if identity.account() != resource.account.as_str()
            || identity.region() != resource.region.as_str()
            || identity.id() != resource.id.as_str()
            || !resource.kind.as_str().eq_ignore_ascii_case(identity.kind())
            || !resource_kind_matches(resource)
        {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        let policy_id =
            policy_for_resource(resource).ok_or(VerifiedNetworkError::IdentityMismatch)?;
        let reported_scope_state = recomputed_scope_state(assessment);
        let authenticated_native_scope = assessment.has_authenticated_native_scope();
        let reference_state = recomputed_reference_state(assessment, reported_scope_state);
        let reported_decision = if !assessment.forward.is_empty() || !assessment.reverse.is_empty()
        {
            NeighborhoodDecision::ReferenceClaimsObserved
        } else if reported_scope_state == ScopeState::Complete
            && reference_state == ReferenceState::Complete
        {
            NeighborhoodDecision::Isolated
        } else {
            NeighborhoodDecision::Indeterminate
        };
        if assessment.scope_state != reported_scope_state
            || assessment.reference_state != reference_state
            || assessment.decision != reported_decision
            || assessment.missing_scope != assessment.scope_outcomes.is_none()
            || assessment.expected_scope_count.is_some() != assessment.scope_outcomes.is_some()
            || reported_scope_state == ScopeState::Complete && !authenticated_native_scope
        {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }

        let scope_state = if reported_scope_state == ScopeState::Missing {
            ScopeState::Missing
        } else if reported_scope_state == ScopeState::Complete && authenticated_native_scope {
            ScopeState::Complete
        } else {
            ScopeState::Incomplete
        };
        let signal = if reported_decision == NeighborhoodDecision::ReferenceClaimsObserved {
            NeighborhoodDecision::ReferenceClaimsObserved
        } else {
            NeighborhoodDecision::Indeterminate
        };
        let scope_outcome = match (scope_state, assessment.scope_outcomes) {
            (ScopeState::Missing, _) | (_, None) => ScopeOutcome::Unobserved,
            (ScopeState::Complete, Some(outcomes))
                if outcomes
                    .iter()
                    .all(|outcome| *outcome == ScopeOutcome::Complete) =>
            {
                ScopeOutcome::Complete
            }
            (_, Some(_)) => ScopeOutcome::Partial,
        };
        Ok(Self {
            resource,
            policy_id,
            signal,
            scope_state,
            scope_outcome,
        })
    }
}

fn recomputed_scope_state(assessment: &NeighborhoodAssessment<'_, '_, '_, '_>) -> ScopeState {
    let (Some(expected), Some(outcomes)) =
        (assessment.expected_scope_count, assessment.scope_outcomes)
    else {
        return if assessment.expected_scope_count.is_none() && assessment.scope_outcomes.is_none() {
            ScopeState::Missing
        } else {
            ScopeState::Incomplete
        };
    };
    if assessment.scope_state == ScopeState::Incomplete
        || expected != outcomes.len()
        || !outcomes
            .iter()
            .all(|outcome| *outcome == ScopeOutcome::Complete)
        || assessment.authority_scope.is_none()
    {
        ScopeState::Incomplete
    } else {
        ScopeState::Complete
    }
}

fn recomputed_reference_state(
    assessment: &NeighborhoodAssessment<'_, '_, '_, '_>,
    scope_state: ScopeState,
) -> ReferenceState {
    let forward = combined_reference_state(
        assessment
            .forward
            .iter()
            .map(|outcome| reference_state_of(outcome)),
    );
    let reverse = combined_reference_state(
        assessment
            .reverse
            .iter()
            .map(|reference| reference_state_of(reference.outcome())),
    );
    match (forward, reverse) {
        (Some(left), Some(right)) => merge_reference_state(left, right),
        (Some(state), None) | (None, Some(state)) => state,
        (None, None) if scope_state == ScopeState::Complete => ReferenceState::Complete,
        (None, None) => ReferenceState::UnverifiedClaim,
    }
}

fn combined_reference_state(
    states: impl Iterator<Item = ReferenceState>,
) -> Option<ReferenceState> {
    let mut states = states;
    let first = states.next()?;
    Some(states.fold(first, merge_reference_state))
}

fn reference_state_of(outcome: &ReferenceOutcome<'_>) -> ReferenceState {
    match outcome.claimed_resolution() {
        Resolution::Unresolved => ReferenceState::Unresolved,
        Resolution::Ambiguous(_) if outcome.resolution() == ResolutionStatus::VerifiedAmbiguous => {
            ReferenceState::Ambiguous
        }
        Resolution::Resolved(_) if outcome.resolution() == ResolutionStatus::VerifiedResolved => {
            ReferenceState::Complete
        }
        Resolution::Ambiguous(_) | Resolution::Resolved(_) => ReferenceState::UnverifiedClaim,
    }
}

fn merge_reference_state(left: ReferenceState, right: ReferenceState) -> ReferenceState {
    match (left, right) {
        (ReferenceState::Unresolved, _) | (_, ReferenceState::Unresolved) => {
            ReferenceState::Unresolved
        }
        (ReferenceState::UnverifiedClaim, _) | (_, ReferenceState::UnverifiedClaim) => {
            ReferenceState::UnverifiedClaim
        }
        (ReferenceState::Ambiguous, _) | (_, ReferenceState::Ambiguous) => {
            ReferenceState::Ambiguous
        }
        _ => ReferenceState::Complete,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProvisionalUsageReason {
    ManifestRowsAreUnauthenticated,
}

#[derive(Clone, Debug)]
pub struct ProvisionalRoute53Usage<'a> {
    resource: &'a ResourceKey,
    quantity: UsageQuantity,
    interval_start_ms: i64,
    interval_end_ms: i64,
    source_evidence: String,
    reason: ProvisionalUsageReason,
}

impl<'a> ProvisionalRoute53Usage<'a> {
    pub const fn resource(&self) -> &'a ResourceKey {
        self.resource
    }

    pub const fn quantity(&self) -> UsageQuantity {
        self.quantity
    }

    pub const fn interval(&self) -> (i64, i64) {
        (self.interval_start_ms, self.interval_end_ms)
    }

    pub fn source_evidence(&self) -> &str {
        &self.source_evidence
    }

    pub const fn reason(&self) -> ProvisionalUsageReason {
        self.reason
    }
}

#[derive(Clone, Copy, Debug)]
pub struct VerifiedRoute53Usage<'a> {
    resource: &'a ResourceKey,
    quantity: UsageQuantity,
    interval_start_ms: i64,
    interval_end_ms: i64,
    production_authorized: bool,
}

impl<'a> VerifiedRoute53Usage<'a> {
    pub fn from_record(_observation: &'a Observation) -> Result<Self, VerifiedNetworkError> {
        Err(VerifiedNetworkError::UnverifiedQuantity)
    }

    pub const fn resource(&self) -> &'a ResourceKey {
        self.resource
    }

    pub const fn quantity(&self) -> UsageQuantity {
        self.quantity
    }

    pub const fn interval(&self) -> (i64, i64) {
        (self.interval_start_ms, self.interval_end_ms)
    }

    pub const fn production_authorized(&self) -> bool {
        self.production_authorized
    }
}

impl<'a> ProvisionalRoute53Usage<'a> {
    #[cfg(not(inventory_verus))]
    pub fn from_bill_reconciliation<'id, 'data>(
        resource: &'a ResourceKey,
        reconciliation: &BillReconciliation<'id, 'data>,
        contribution_index: usize,
    ) -> Result<Self, VerifiedNetworkError> {
        if reconciliation.status() != BillCalculationStatus::ProvisionalUnverified
            || reconciliation.evidence_qualification()
                != BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource
        {
            return Err(VerifiedNetworkError::UntrustedBillingSource);
        }
        let selected = *reconciliation
            .contributions()
            .get(contribution_index)
            .ok_or(VerifiedNetworkError::UnverifiedQuantity)?;
        let key = selected.key();
        let mut matching_total = None;
        for (total_index, total) in reconciliation.totals().iter().enumerate() {
            if total.key() == key {
                matching_total = reconciliation.total_contributions(total_index);
                break;
            }
        }
        let (_, contributions) = matching_total.ok_or(VerifiedNetworkError::UnverifiedQuantity)?;
        let selected_is_in_total = contributions.iter().any(|candidate| {
            candidate.source_file_index() == selected.source_file_index()
                && candidate.source_line_index() == selected.source_line_index()
        });
        if !selected_is_in_total {
            return Err(VerifiedNetworkError::UnverifiedQuantity);
        }
        let mut intervals = Vec::new();
        let mut payer_account = None;
        intervals
            .try_reserve_exact(contributions.len())
            .map_err(|_| VerifiedNetworkError::UnverifiedQuantity)?;
        let mut quantity_scaled = 0_i128;
        let mut source_evidence = String::from("CUR2:");
        for contribution in contributions {
            let source = reconciliation
                .source_evidence()
                .get(contribution.source_file_index())
                .ok_or(VerifiedNetworkError::UnverifiedQuantity)?;
            if !matches!(
                source.source_identity(),
                BillSourceIdentity::ManifestContentChecksum(_)
            ) {
                return Err(VerifiedNetworkError::UntrustedBillingSource);
            }
            if contribution.key().period() != key.period()
                || contribution.key().currency() != key.currency()
            {
                return Err(VerifiedNetworkError::IdentityMismatch);
            }
            use std::fmt::Write as _;
            write!(
                &mut source_evidence,
                "{}:{:02x?}:row={};",
                contribution.source_file_id(),
                source.content_checksum(),
                contribution.source_line().row_number(),
            )
            .map_err(|_| VerifiedNetworkError::UntrustedBillingSource)?;
            let (_, row_numbers) = reconciliation
                .source_rows(contribution.source_file_index())
                .ok_or(VerifiedNetworkError::UnverifiedQuantity)?;
            if row_numbers
                .binary_search(&contribution.source_line().row_number())
                .is_err()
            {
                return Err(VerifiedNetworkError::UnverifiedQuantity);
            }
            let line = contribution.source_line();
            Self::validate_bill_line(resource, line)?;
            let line_payer = line.normalized().payer_account();
            if payer_account.is_some_and(|payer| payer != line_payer) {
                return Err(VerifiedNetworkError::IdentityMismatch);
            }
            payer_account = Some(line_payer);
            let interval = line.usage_interval();
            let start = parse_utc(interval.start())
                .map_err(|_| VerifiedNetworkError::UnverifiedQuantity)?
                .value();
            let end = parse_utc(interval.end())
                .map_err(|_| VerifiedNetworkError::UnverifiedQuantity)?
                .value();
            intervals.push((start, end));
            quantity_scaled = quantity_scaled
                .checked_add(line.usage_amount().scaled_units())
                .ok_or(VerifiedNetworkError::UnverifiedQuantity)?;
        }
        intervals.sort_unstable_by_key(|(start, _)| *start);
        let (interval_start_ms, first_end) = *intervals
            .first()
            .ok_or(VerifiedNetworkError::UnverifiedQuantity)?;
        let mut interval_end_ms = first_end;
        for (start, end) in intervals.iter().copied().skip(1) {
            if start != interval_end_ms || end <= start {
                return Err(VerifiedNetworkError::UnverifiedQuantity);
            }
            interval_end_ms = end;
        }
        if interval_end_ms <= interval_start_ms || quantity_scaled <= 0 {
            return Err(VerifiedNetworkError::UnverifiedQuantity);
        }
        let quantity = UsageQuantity::new(
            Unit::Hours,
            crate::prices::p01::DecimalScaled::from_scaled(quantity_scaled),
        )
        .map_err(|_| VerifiedNetworkError::UnverifiedQuantity)?;
        Ok(Self {
            resource,
            quantity,
            interval_start_ms,
            interval_end_ms,
            source_evidence,
            reason: ProvisionalUsageReason::ManifestRowsAreUnauthenticated,
        })
    }

    #[cfg(not(inventory_verus))]
    fn validate_bill_line(
        resource: &ResourceKey,
        line: Cur2Line<'_>,
    ) -> Result<(), VerifiedNetworkError> {
        if !resource_kind_matches_for_policy(PolicyId::UnreferencedResolverEndpoint, resource) {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        let normalized = line.normalized();
        if normalized.usage_account() != Some(resource.account.as_str())
            || normalized.region() != resource.region.as_str()
            || normalized.service() != ROUTE53_PRICE_SERVICE
            || normalized.resource_id() != Some(resource.id.as_str())
            || normalized.payer_account().is_empty()
            || line.currency() != crate::prices::p01::Currency::USD
        {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        if line.line_item_type() != "Usage"
            || !resolver_usage_type_matches(resource.region.as_str(), normalized.usage())
            || line.usage_amount().scaled_units() <= 0
        {
            return Err(VerifiedNetworkError::UnverifiedQuantity);
        }
        let interval = line.usage_interval();
        let start =
            parse_utc(interval.start()).map_err(|_| VerifiedNetworkError::UnverifiedQuantity)?;
        let end =
            parse_utc(interval.end()).map_err(|_| VerifiedNetworkError::UnverifiedQuantity)?;
        if end.value() <= start.value() {
            return Err(VerifiedNetworkError::UnverifiedQuantity);
        }
        UsageQuantity::new(Unit::Hours, line.usage_amount())
            .map_err(|_| VerifiedNetworkError::UnverifiedQuantity)?;
        Ok(())
    }
}

fn resolver_usage_type_matches(region: &str, usage_type: &str) -> bool {
    let code = match region {
        "us-east-1" => "USE1",
        "us-east-2" => "USE2",
        "us-west-1" => "USW1",
        "us-west-2" => "USW2",
        "af-south-1" => "AFS1",
        "ap-east-1" => "APE1",
        "ap-east-2" => "APE2",
        "ap-northeast-1" => "APN1",
        "ap-northeast-2" => "APN2",
        "ap-northeast-3" => "APN3",
        "ap-southeast-1" => "APS1",
        "ap-southeast-2" => "APS2",
        "ap-southeast-3" => "APS4",
        "ap-southeast-4" => "APS6",
        "ap-southeast-5" => "APS7",
        "ap-southeast-6" => "APS8",
        "ap-southeast-7" => "APS9",
        "ap-south-1" => "APS3",
        "ap-south-2" => "APS5",
        "ca-central-1" => "CAN1",
        "ca-west-1" => "CAN2",
        "cn-north-1" => "CNN1",
        "cn-northwest-1" => "CNN2",
        "eu-central-1" => "EUC1",
        "eu-central-2" => "EUC2",
        "eu-north-1" => "EUN1",
        "eu-south-1" => "EUS1",
        "eu-south-2" => "EUS2",
        "eu-west-1" => "EUW1",
        "eu-west-2" => "EUW2",
        "eu-west-3" => "EUW3",
        "il-central-1" => "ILC1",
        "me-central-1" => "MEC1",
        "me-south-1" => "MES1",
        "mx-central-1" => "MXC1",
        "sa-east-1" => "SAE1",
        "us-gov-west-1" => "UGW1",
        "us-gov-east-1" => "UGE1",
        _ => return false,
    };
    usage_type.strip_prefix(code).is_some_and(|suffix| {
        suffix == "-ResolverNetworkInterface"
            || suffix == "-ResolverNetworkInterface-SecurityEnabled"
    })
}

#[derive(Clone, Debug)]
pub struct VerifiedNetworkPrice {
    resource_digest: [u8; 32],
    policy_id: PolicyId,
    subject: SubjectId,
    region: RegionId,
    unit: Unit,
    quantity_scaled: i128,
    rate: Rate,
    amount: Money,
    evidence_source: String,
}

impl VerifiedNetworkPrice {
    pub fn price(
        resource: &ResourceKey,
        index: &PriceIndex,
        query: ItemRateQuery<'_>,
        quantity: UsageQuantity,
        expected_unit: Unit,
    ) -> Result<Self, VerifiedNetworkError> {
        let policy_id =
            policy_for_resource(resource).ok_or(VerifiedNetworkError::IdentityMismatch)?;
        if query.service_code != ROUTE53_PRICE_SERVICE
            || query.region != &resource.region
            || index.region() != &resource.region
            || quantity.unit() != Unit::Hours
            || expected_unit != Unit::Hours
        {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        let priced = price_item_quantity(index, query, quantity)?;
        let selected = priced.selected();
        let rate = selected
            .rate()
            .as_rate()
            .ok_or(ItemPricingError::UnsupportedRate)?;
        let dimensions = selected.offer().dimensions();
        let dimension = |name: &str| {
            dimensions
                .iter()
                .find(|(key, _)| key.as_str() == name)
                .map(|(_, value)| value.as_str())
        };
        let resolver_region_code = match resource.region.as_str() {
            "us-east-1" => Some("USE1"),
            "us-east-2" => Some("USE2"),
            "us-west-1" => Some("USW1"),
            "us-west-2" => Some("USW2"),
            "af-south-1" => Some("AFS1"),
            "ap-east-1" => Some("APE1"),
            "ap-east-2" => Some("APE2"),
            "ap-northeast-1" => Some("APN1"),
            "ap-northeast-2" => Some("APN2"),
            "ap-northeast-3" => Some("APN3"),
            "ap-southeast-1" => Some("APS1"),
            "ap-southeast-2" => Some("APS2"),
            "ap-south-1" => Some("APS3"),
            "ap-southeast-3" => Some("APS4"),
            "ap-south-2" => Some("APS5"),
            "ap-southeast-4" => Some("APS6"),
            "ap-southeast-5" => Some("APS7"),
            "ap-southeast-6" => Some("APS8"),
            "ap-southeast-7" => Some("APS9"),
            "ca-central-1" => Some("CAN1"),
            "ca-west-1" => Some("CAN2"),
            "cn-north-1" => Some("CNN1"),
            "cn-northwest-1" => Some("CNN2"),
            "eu-central-1" => Some("EUC1"),
            "eu-central-2" => Some("EUC2"),
            "eu-north-1" => Some("EUN1"),
            "eu-south-1" => Some("EUS1"),
            "eu-south-2" => Some("EUS2"),
            "eu-west-1" => Some("EUW1"),
            "eu-west-2" => Some("EUW2"),
            "eu-west-3" => Some("EUW3"),
            "il-central-1" => Some("ILC1"),
            "me-central-1" => Some("MEC1"),
            "me-south-1" => Some("MES1"),
            "mx-central-1" => Some("MXC1"),
            "sa-east-1" => Some("SAE1"),
            "us-gov-west-1" => Some("UGW1"),
            "us-gov-east-1" => Some("UGE1"),
            _ => None,
        };
        let pricing_identity_matches = match policy_id {
            PolicyId::UnreferencedResolverEndpoint => resolver_region_code.is_some_and(|code| {
                [
                    format!("{code}-ResolverNetworkInterface"),
                    format!("{code}-ResolverNetworkInterface-SecurityEnabled"),
                ]
                .iter()
                .any(|expected| dimension("usagetype") == Some(expected.as_str()))
            }),
            PolicyId::UnusedPrivateHostedZone => false,
        };
        if rate.unit() != Unit::Hours
            || !matches!(selected.rate().unit(), "Hrs" | "Hours" | "hours")
            || dimension("servicecode") != Some(ROUTE53_PRICE_SERVICE)
            || dimension("regionCode") != Some(resource.region.as_str())
            || !pricing_identity_matches
        {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        let digest = *resource.digest().as_bytes();
        let evidence_source = format!(
            "AwsPriceList:{}:{:02x?}:service={}:unit={}:region={}:sku={}:rate={}",
            index.publication_timestamp(),
            index.source_sha256(),
            query.service_code,
            selected.rate().unit(),
            resource.region.as_str(),
            selected.offer().sku(),
            selected.rate().identity(),
        );
        Ok(Self {
            resource_digest: digest,
            policy_id,
            subject: subject_for(resource),
            region: region_for(resource),
            unit: rate.unit(),
            quantity_scaled: quantity.amount().scaled_units(),
            rate,
            amount: priced.priced().amount(),
            evidence_source,
        })
    }

    pub const fn amount(&self) -> Money {
        self.amount
    }

    pub fn evidence_source(&self) -> &str {
        &self.evidence_source
    }
}

#[derive(Clone, Debug)]
pub struct VerifiedNetworkObservation<'a> {
    policy_id: PolicyId,
    dependency: VerifiedRoute53Dependency<'a>,
    usage: VerifiedRoute53Usage<'a>,
    price: Option<&'a VerifiedNetworkPrice>,
    interval_start_ms: i64,
    interval_end_ms: i64,
    source_evidence: String,
}

#[cfg(not(inventory_verus))]
pub fn assess_bill_reconciliation_provisionally<'a>(
    policy_id: PolicyId,
    dependency: VerifiedRoute53Dependency<'a>,
    reconciliation: &BillReconciliation<'_, '_>,
    contribution_index: usize,
    price: Option<&'a VerifiedNetworkPrice>,
) -> Result<ProvisionalNetworkAssessment, VerifiedNetworkError> {
    if policy_id != PolicyId::UnreferencedResolverEndpoint {
        return Err(VerifiedNetworkError::UnverifiedQuantity);
    }
    let usage = ProvisionalRoute53Usage::from_bill_reconciliation(
        dependency.resource,
        reconciliation,
        contribution_index,
    )?;
    assess_provisional_bill_usage(policy_id, dependency, usage, price)
}

#[derive(Clone, Debug)]
pub struct VerifiedNetworkSavings {
    pub assessment: super::Assessment,
    pub savings: e05::Assessment,
    pub usage_authorized: bool,
}

#[derive(Clone, Debug)]
pub struct ProvisionalNetworkAssessment {
    pub assessment: super::Assessment,
    pub savings: e05::Assessment,
    pub usage_reason: ProvisionalUsageReason,
    pub source_evidence: String,
}

pub fn assess_provisional_bill_usage<'a>(
    policy_id: PolicyId,
    dependency: VerifiedRoute53Dependency<'a>,
    usage: ProvisionalRoute53Usage<'a>,
    price: Option<&'a VerifiedNetworkPrice>,
) -> Result<ProvisionalNetworkAssessment, VerifiedNetworkError> {
    let source_evidence = usage.source_evidence.clone();
    let reason = usage.reason;
    let input = VerifiedNetworkObservation::from_provisional_bill_usage(
        policy_id, dependency, usage, price,
    )?;
    let result = assess_verified(&input)?;
    if result.usage_authorized || !result.savings.amounts().is_empty() {
        return Err(VerifiedNetworkError::UntrustedBillingSource);
    }
    Ok(ProvisionalNetworkAssessment {
        assessment: result.assessment,
        savings: result.savings,
        usage_reason: reason,
        source_evidence,
    })
}

impl<'a> VerifiedNetworkObservation<'a> {
    pub fn from_record(
        policy_id: PolicyId,
        observation: &'a Observation,
        dependency: VerifiedRoute53Dependency<'a>,
        price: Option<&'a VerifiedNetworkPrice>,
        interval_start_ms: i64,
        interval_end_ms: i64,
        source_evidence: &'a str,
    ) -> Result<Self, VerifiedNetworkError> {
        let resource = observation.key();
        if dependency.resource != resource
            || dependency.policy_id != policy_id
            || !resource_kind_matches_for_policy(policy_id, resource)
        {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        if let Some(price) = price
            && (price.resource_digest != *resource.digest().as_bytes()
                || price.policy_id != policy_id
                || price.subject != subject_for(resource)
                || price.region != region_for(resource)
                || price.unit != Unit::Hours)
        {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        let usage = VerifiedRoute53Usage::from_record(observation)?;
        Ok(Self {
            policy_id,
            dependency,
            usage,
            price,
            interval_start_ms,
            interval_end_ms,
            source_evidence: source_evidence.to_owned(),
        })
    }

    #[cfg(not(inventory_verus))]
    pub fn from_provisional_bill_usage(
        policy_id: PolicyId,
        dependency: VerifiedRoute53Dependency<'a>,
        usage: ProvisionalRoute53Usage<'a>,
        price: Option<&'a VerifiedNetworkPrice>,
    ) -> Result<Self, VerifiedNetworkError> {
        if dependency.policy_id != policy_id
            || dependency.resource != usage.resource
            || policy_id != PolicyId::UnreferencedResolverEndpoint
            || !resource_kind_matches_for_policy(policy_id, usage.resource)
        {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        if let Some(price) = price
            && (price.resource_digest != *usage.resource.digest().as_bytes()
                || price.policy_id != policy_id
                || price.subject != subject_for(usage.resource)
                || price.region != region_for(usage.resource)
                || price.unit != usage.quantity.unit())
        {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        Ok(Self {
            policy_id,
            dependency,
            usage: VerifiedRoute53Usage {
                resource: usage.resource,
                quantity: usage.quantity,
                interval_start_ms: usage.interval_start_ms,
                interval_end_ms: usage.interval_end_ms,
                production_authorized: false,
            },
            price,
            interval_start_ms: usage.interval_start_ms,
            interval_end_ms: usage.interval_end_ms,
            source_evidence: usage.source_evidence,
        })
    }
}

pub fn assess_verified(
    input: &VerifiedNetworkObservation<'_>,
) -> Result<VerifiedNetworkSavings, VerifiedNetworkError> {
    let resource = input.dependency.resource;
    let subject = subject_for(resource);
    let interval_ms = input
        .interval_end_ms
        .checked_sub(input.interval_start_ms)
        .and_then(|value| u64::try_from(value).ok());
    let observed_at_ms = u64::try_from(input.interval_end_ms).ok();
    let evidence = NetworkEvidence {
        kind: Some(kind_for(input.policy_id)),
        subject: Some(subject),
        source: Some(source_for(input.policy_id)),
        region: Some(region_for(resource)),
        observed_at_ms,
        interval_ms,
        lookback_ms: match input.policy_id {
            PolicyId::UnreferencedResolverEndpoint => None,
            PolicyId::UnusedPrivateHostedZone => Some(decision::HOSTED_ZONE_LOOKBACK_MS),
        },
        dependency_scope: scope_for(
            input.policy_id,
            input.dependency.scope_state,
            input.dependency.scope_outcome,
        ),
        quantity_scaled: Some(input.usage.quantity.amount().scaled_units()),
        signal: signal_for(input.dependency.signal),
    };
    let price = input.price.map(|verified| NetworkPrice {
        subject: verified.subject,
        interval_ms: interval_ms.unwrap_or(0),
        source: source_for(input.policy_id),
        provenance: Some(PriceProvenance::AwsPriceList),
        rate: verified.rate,
    });
    if input.usage.production_authorized
        && let Some(verified) = input.price
    {
        if verified.quantity_scaled != input.usage.quantity.amount().scaled_units() {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        let repriced = price_quantity(verified.rate, input.usage.quantity)?.amount();
        if repriced != verified.amount {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
    }
    let observation = NetworkObservation {
        policy_id: input.policy_id,
        evidence,
        price,
    };
    let mut assessment = assess(&observation);
    let admitted = input.usage.production_authorized
        && assessment.priced.is_some_and(|priced| {
            decision::verified_savings_admitted(
                assessment.decision,
                assessment.policy_id,
                input.policy_id,
                assessment.subject,
                priced.subject,
                Some(priced.provenance),
                priced.amount.scaled_units(),
            )
        });
    let mut recommendations = Vec::new();
    let mut scopes = Vec::new();
    if admitted {
        let priced = assessment
            .priced
            .ok_or(VerifiedNetworkError::IdentityMismatch)?;
        let verified = input.price.ok_or(VerifiedNetworkError::IdentityMismatch)?;
        recommendations.push(e05::Recommendation {
            resource,
            component: "route53",
            interval_start_ms: input.interval_start_ms,
            interval_end_ms: input.interval_end_ms,
            alternative_group: input.policy_id.as_str(),
            estimate: Estimate::Gross(priced.amount),
            verified: Some(priced.amount),
            eligible: true,
            source_evidence: verified.evidence_source(),
        });
    } else if !input.usage.production_authorized && assessment.priced.is_some() {
        assessment.priced = None;
        assessment.unpriced_reason = Some(UnpricedReason::MissingProvenance);
    }
    scopes.push(e05::ResourceScope {
        resource,
        outcome: input.dependency.scope_outcome,
        source_evidence: &input.source_evidence,
    });
    let savings = e05::deduplicate(&recommendations, &scopes)?;
    Ok(VerifiedNetworkSavings {
        assessment,
        savings,
        usage_authorized: input.usage.production_authorized,
    })
}

fn resource_kind_matches(resource: &ResourceKey) -> bool {
    policy_for_resource(resource).is_some()
}

fn policy_for_resource(resource: &ResourceKey) -> Option<PolicyId> {
    if resource_kind_matches_for_policy(PolicyId::UnreferencedResolverEndpoint, resource) {
        Some(PolicyId::UnreferencedResolverEndpoint)
    } else if resource_kind_matches_for_policy(PolicyId::UnusedPrivateHostedZone, resource) {
        Some(PolicyId::UnusedPrivateHostedZone)
    } else {
        None
    }
}

fn resource_kind_matches_for_policy(policy_id: PolicyId, resource: &ResourceKey) -> bool {
    let expected = match policy_id {
        PolicyId::UnreferencedResolverEndpoint => "AWS::Route53Resolver::ResolverEndpoint",
        PolicyId::UnusedPrivateHostedZone => "AWS::Route53::HostedZone",
    };
    resource.kind.as_str().eq_ignore_ascii_case(expected)
}

fn kind_for(policy_id: PolicyId) -> NetworkKind {
    match policy_id {
        PolicyId::UnreferencedResolverEndpoint => NetworkKind::ResolverEndpoint,
        PolicyId::UnusedPrivateHostedZone => NetworkKind::PrivateHostedZone,
    }
}

fn source_for(policy_id: PolicyId) -> AwsSource {
    match policy_id {
        PolicyId::UnreferencedResolverEndpoint => AwsSource::Route53Resolver,
        PolicyId::UnusedPrivateHostedZone => AwsSource::Route53HostedZones,
    }
}

fn scope_for(
    policy_id: PolicyId,
    scope_state: ScopeState,
    outcome: ScopeOutcome,
) -> Option<DependencyScope> {
    if scope_state != ScopeState::Complete || outcome != ScopeOutcome::Complete {
        return None;
    }
    match policy_id {
        PolicyId::UnreferencedResolverEndpoint => {
            Some(DependencyScope::ResolverRuleAndVpcAssociations)
        }
        PolicyId::UnusedPrivateHostedZone => {
            Some(DependencyScope::HostedZoneQueryLogsAndVpcAssociations)
        }
    }
}

fn signal_for(signal: NeighborhoodDecision) -> NetworkSignal {
    match signal {
        NeighborhoodDecision::ReferenceClaimsObserved => NetworkSignal::Active,
        NeighborhoodDecision::Isolated => NetworkSignal::Candidate,
        NeighborhoodDecision::Indeterminate => NetworkSignal::Unknown,
    }
}

fn subject_for(resource: &ResourceKey) -> SubjectId {
    SubjectId(u64::from_be_bytes(
        resource
            .digest()
            .as_bytes()
            .first_chunk()
            .copied()
            .unwrap_or_default(),
    ))
}

fn region_for(resource: &ResourceKey) -> RegionId {
    let digest = blake3::hash(resource.region.as_str().as_bytes());
    RegionId(u64::from_be_bytes(
        digest.as_bytes().first_chunk().copied().unwrap_or_default(),
    ))
}
