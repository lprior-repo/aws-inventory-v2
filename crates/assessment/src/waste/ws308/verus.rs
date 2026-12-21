use super::core::{classify, CheckId, Decision, DeleteEvidence};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreResult {
    Cost { eligibility: super::core::Eligibility<'static> },
    NoMatch,
    NotAssessed,
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        CoreResult::Cost { eligibility } => classify(id, evidence) == Decision::Eligible(eligibility),
        CoreResult::NoMatch => classify(id, evidence) == Decision::NoMatch,
        CoreResult::NotAssessed => matches!(classify(id, evidence), Decision::NotAssessed(_))
            || matches!(classify(id, evidence), Decision::Eligible(_)),
    },
))]
pub(crate) fn assess_core(
    id: CheckId,
    evidence: DeleteEvidence<'static>,
    rate_available: bool,
    quantity_priceable: bool,
) -> CoreResult {
    match super::classify(id, evidence) {
        Decision::NoMatch => CoreResult::NoMatch,
        Decision::NotAssessed(_) => CoreResult::NotAssessed,
        Decision::Eligible(_)
            if !rate_available || !quantity_priceable => CoreResult::NotAssessed,
        Decision::Eligible(eligibility) => CoreResult::Cost { eligibility },
    }
}
