use super::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreResult {
    Cost { id: CheckId, subject: &'static str, evidence_reference: &'static str, period: i64, days_short: i64 },
    NoMatch,
    NotAssessed,
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    !kind_matches ==> result == CoreResult::NoMatch,
    kind_matches && (!scope_complete || delete_observation == DeleteObservation::Missing)
        ==> result == CoreResult::NotAssessed,
    kind_matches && scope_complete && delete_observation == DeleteObservation::NotObserved
        ==> result == CoreResult::NoMatch,
    kind_matches && scope_complete && delete_observation == DeleteObservation::Observed && (!has_subject || !has_evidence || !interval_valid || !lookback_valid || protected)
        ==> result == CoreResult::NotAssessed,
    kind_matches && scope_complete && delete_observation == DeleteObservation::Observed && has_subject && has_evidence && interval_valid && lookback_valid && !protected && days_short <= 0
        ==> result == CoreResult::NoMatch,
    kind_matches && scope_complete && delete_observation == DeleteObservation::Observed && has_subject && has_evidence && interval_valid && lookback_valid && !protected && days_short > 0 && rate_available && quantity_priceable
        ==> result == CoreResult::Cost { id, subject, evidence_reference, period, days_short },
    kind_matches && scope_complete && delete_observation == DeleteObservation::Observed && has_subject && has_evidence && interval_valid && lookback_valid && !protected && days_short > 0 && (!rate_available || !quantity_priceable)
        ==> result == CoreResult::NotAssessed,
))]
pub(crate) fn assess_core(
    id: CheckId,
    kind_matches: bool,
    subject: &'static str,
    evidence_reference: &'static str,
    period: i64,
    days_short: i64,
    scope_complete: bool,
    delete_observation: DeleteObservation,
    has_subject: bool,
    has_evidence: bool,
    interval_valid: bool,
    lookback_valid: bool,
    protected: bool,
    rate_available: bool,
    quantity_priceable: bool,
) -> CoreResult {
    if !kind_matches {
        return CoreResult::NoMatch;
    }
    if !scope_complete || delete_observation == DeleteObservation::Missing {
        return CoreResult::NotAssessed;
    }
    if delete_observation == DeleteObservation::NotObserved {
        return CoreResult::NoMatch;
    }
    if !has_subject || !has_evidence || !interval_valid || !lookback_valid || protected {
        return CoreResult::NotAssessed;
    }
    if days_short <= 0 {
        return CoreResult::NoMatch;
    }
    if !rate_available || !quantity_priceable {
        return CoreResult::NotAssessed;
    }
    CoreResult::Cost { id, subject, evidence_reference, period, days_short }
}
