#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

use crate::finance::cur2_adapter::{Cur2Line, MAX_CUR2_IDENTITY_BYTES};
use crate::prices::p01::Money;
use thiserror::Error;
#[cfg(inventory_verus)]
use vstd::prelude::*;

mod decision;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CostDisposition {
    #[cfg_attr(flux, flux::variant(CostDisposition[0]))]
    Shared,
    #[cfg_attr(flux, flux::variant(CostDisposition[1]))]
    Allocated,
    #[cfg_attr(flux, flux::variant(CostDisposition[2]))]
    Unallocated,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceScope<'a> {
    payer_account: &'a str,
    usage_account: &'a str,
    region: &'a str,
    service: &'a str,
    resource_id: &'a str,
    billing_period: Option<&'a str>,
}

#[cfg(inventory_verus)]
verus! {
    impl<'a> ResourceScope<'a> {
        closed spec fn matches_identity_projection(self, line: &Cur2Line<'_>) -> bool {
            line.normalized().payer_projection() == self.payer_account
                && line.normalized().usage_account_projection() == self.usage_account
                && line.normalized().region_projection() == self.region
                && line.normalized().service_projection() == self.service
                && line.resource_projection() == Some(self.resource_id)
        }

        closed spec fn matches_projection(self, line: &Cur2Line<'_>) -> bool {
            self.matches_identity_projection(line)
                && self.billing_period.is_some()
                && self.billing_period->Some_0 == line.normalized().period_projection()
        }
    }
}

impl<'a> ResourceScope<'a> {
    pub const fn new(
        payer_account: &'a str,
        usage_account: &'a str,
        region: &'a str,
        service: &'a str,
        resource_id: &'a str,
        billing_period: &'a str,
    ) -> Self {
        Self { payer_account, usage_account, region, service, resource_id, billing_period: Some(billing_period) }
    }

    pub const fn payer_account(self) -> &'a str { self.payer_account }
    pub const fn usage_account(self) -> &'a str { self.usage_account }
    pub const fn region(self) -> &'a str { self.region }
    pub const fn service(self) -> &'a str { self.service }
    pub const fn resource_id(self) -> &'a str { self.resource_id }
    pub const fn billing_period(self) -> Option<&'a str> { self.billing_period }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == self.matches_identity_projection(line),
    ))]
    fn matches_identity(self, line: &Cur2Line<'_>) -> bool {
        let normalized = line.normalized();
        normalized.payer_account() == self.payer_account
            && normalized.usage_account() == Some(self.usage_account)
            && normalized.region() == self.region
            && normalized.service() == self.service
            && line.resource_id() == Some(self.resource_id)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == self.matches_projection(line),
    ))]
    fn matches(self, line: &Cur2Line<'_>) -> bool {
        self.matches_identity(line)
            && self.billing_period == Some(line.normalized().period())
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnershipEvidenceState {
    #[cfg_attr(flux, flux::variant(OwnershipEvidenceState[0]))]
    Unavailable,
    #[cfg_attr(flux, flux::variant(OwnershipEvidenceState[1]))]
    Partial,
    #[cfg_attr(flux, flux::variant(OwnershipEvidenceState[2]))]
    Shared,
    #[cfg_attr(flux, flux::variant(OwnershipEvidenceState[3]))]
    Exclusive,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OwnershipMarker<'a> {
    #[cfg_attr(flux, flux::variant(OwnershipMarker[0]))]
    Unavailable,
    #[cfg_attr(flux, flux::variant(OwnershipMarker[1]))]
    Partial,
    #[cfg_attr(flux, flux::variant(OwnershipMarker[2]))]
    Shared,
    #[cfg_attr(flux, flux::variant((&str) -> OwnershipMarker[3]))]
    Exclusive { owner: &'a str },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnershipEvidence<'a> {
    scope: Option<ResourceScope<'a>>,
    #[cfg_attr(flux, flux::field(OwnershipMarker[code]))]
    marker: OwnershipMarker<'a>,
}

impl<'a> OwnershipEvidence<'a> {
    #[cfg_attr(flux, flux::sig(fn() -> OwnershipEvidence[0]))]
    pub const fn unavailable() -> Self {
        Self { scope: None, marker: OwnershipMarker::Unavailable }
    }

    #[cfg_attr(flux, flux::sig(fn(scope: ResourceScope) -> OwnershipEvidence[1]))]
    pub const fn partial(scope: ResourceScope<'a>) -> Self {
        Self { scope: Some(scope), marker: OwnershipMarker::Partial }
    }

    #[cfg_attr(flux, flux::sig(fn(scope: ResourceScope) -> OwnershipEvidence[2]))]
    pub const fn shared(scope: ResourceScope<'a>) -> Self {
        Self { scope: Some(scope), marker: OwnershipMarker::Shared }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    pub fn exclusive(
        scope: ResourceScope<'a>,
        owner: &'a str,
    ) -> Result<Self, SharedCostError> {
        if owner.trim().is_empty()
            || owner.len() > MAX_CUR2_IDENTITY_BYTES
            || owner.chars().any(char::is_control)
        {
            return Err(SharedCostError::InvalidExclusiveOwner);
        }
        Ok(Self { scope: Some(scope), marker: OwnershipMarker::Exclusive { owner } })
    }

    pub const fn exclusive_owner(&self) -> Option<&'a str> {
        match self.marker {
            OwnershipMarker::Exclusive { owner } => Some(owner),
            _ => None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(disposition: int, evidence_state: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SharedCostAssessment {
    #[cfg_attr(flux, flux::field(CostDisposition[disposition]))]
    disposition: CostDisposition,
    #[cfg_attr(flux, flux::field(OwnershipEvidenceState[evidence_state]))]
    evidence_state: OwnershipEvidenceState,
    shared_amount: Money,
    allocated_amount: Money,
    unallocated_amount: Money,
}

impl SharedCostAssessment {
    pub const fn evidence_state(self) -> OwnershipEvidenceState { self.evidence_state }
    pub const fn disposition(self) -> CostDisposition { self.disposition }
    pub const fn shared_amount(self) -> Money { self.shared_amount }
    pub const fn allocated_amount(self) -> Money { self.allocated_amount }
    pub const fn unallocated_amount(self) -> Money { self.unallocated_amount }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum SharedCostError {
    #[error("ownership evidence does not match the CUR2 resource scope")]
    ScopeMismatch,
    #[error("exclusive ownership evidence must name a bounded, visible owner")]
    InvalidExclusiveOwner,
}

#[cfg_attr(flux, flux::sig(fn(line: &Cur2Line, evidence: OwnershipEvidence[@marker])
    -> Result<SharedCostAssessment{v:
        (marker == 2 && ((v.disposition == 0 && v.evidence_state == 2)
            || (v.disposition == 2 && v.evidence_state == 0)))
        || (marker == 3 && ((v.disposition == 1 && v.evidence_state == 3)
            || (v.disposition == 2 && v.evidence_state == 0)))
        || (marker == 1 && ((v.disposition == 2 && v.evidence_state == 1)
            || (v.disposition == 2 && v.evidence_state == 0)))
        || (marker == 0 && v.disposition == 2 && v.evidence_state == 0)
    }, SharedCostError>[ok]))]
#[cfg_attr(flux, flux::sig(fn(line: &Cur2Line, evidence: OwnershipEvidence[@marker])
    -> Result<SharedCostAssessment{v:
        (marker == 2 && ((v.disposition == 0 && v.evidence_state == 2)
            || (v.disposition == 2 && v.evidence_state == 0)))
        || (marker == 3 && ((v.disposition == 1 && v.evidence_state == 3)
            || (v.disposition == 2 && v.evidence_state == 0)))
        || (marker == 1 && ((v.disposition == 2 && v.evidence_state == 1)
            || (v.disposition == 2 && v.evidence_state == 0)))
        || (marker == 0 && v.disposition == 2 && v.evidence_state == 0)
    }, SharedCostError>[ok]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    evidence.scope.is_some()
        && evidence.scope->Some_0.matches_projection(line)
        && evidence.marker == OwnershipMarker::Shared
        ==> result.is_ok()
            && result->Ok_0.evidence_state == OwnershipEvidenceState::Shared
            && result->Ok_0.disposition == CostDisposition::Shared
            && result->Ok_0.shared_amount == line.normalized().amount()
            && result->Ok_0.allocated_amount == Money::new(0, line.normalized().amount().currency())
            && result->Ok_0.unallocated_amount == Money::new(0, line.normalized().amount().currency()),
    evidence.scope.is_some()
        && evidence.scope->Some_0.matches_identity_projection(line)
        && !evidence.scope->Some_0.matches_projection(line)
        ==> result.is_ok()
            && result->Ok_0.evidence_state == OwnershipEvidenceState::Unavailable
            && result->Ok_0.disposition == CostDisposition::Unallocated
            && result->Ok_0.shared_amount == Money::new(0, line.normalized().amount().currency())
            && result->Ok_0.allocated_amount == Money::new(0, line.normalized().amount().currency())
            && result->Ok_0.unallocated_amount == line.normalized().amount(),
))]
pub fn assess_shared_cost(
    line: &Cur2Line<'_>,
    evidence: OwnershipEvidence<'_>,
) -> Result<SharedCostAssessment, SharedCostError> {
    let evidence_kind = match (evidence.scope, evidence.marker) {
        (None, OwnershipMarker::Unavailable) => decision::EvidenceKind::Unverified,
        (Some(scope), _) if !scope.matches_identity(line) => {
            return Err(SharedCostError::ScopeMismatch);
        }
        (Some(scope), _) if !scope.matches(line) => decision::EvidenceKind::PeriodMismatch,
        (Some(_), OwnershipMarker::Partial) => decision::EvidenceKind::Partial,
        (Some(_), OwnershipMarker::Shared) => decision::EvidenceKind::Shared,
        (Some(_), OwnershipMarker::Exclusive { .. }) => decision::EvidenceKind::Exclusive,
        _ => return Err(SharedCostError::ScopeMismatch),
    };
    let amount = line.normalized().amount();
    let zero = Money::new(0, amount.currency());
    let evidence_state = match evidence_kind {
        decision::EvidenceKind::Shared => OwnershipEvidenceState::Shared,
        decision::EvidenceKind::Exclusive => OwnershipEvidenceState::Exclusive,
        decision::EvidenceKind::Partial => OwnershipEvidenceState::Partial,
        decision::EvidenceKind::PeriodMismatch | decision::EvidenceKind::Unverified => {
            OwnershipEvidenceState::Unavailable
        }
    };
    let disposition = decision::classify(evidence_kind);
    let (shared_amount, allocated_amount, unallocated_amount) = match disposition {
        CostDisposition::Shared => (amount, zero, zero),
        CostDisposition::Allocated => (zero, amount, zero),
        CostDisposition::Unallocated => (zero, zero, amount),
    };
    Ok(SharedCostAssessment {
        evidence_state,
        disposition,
        shared_amount,
        allocated_amount,
        unallocated_amount,
    })
}
