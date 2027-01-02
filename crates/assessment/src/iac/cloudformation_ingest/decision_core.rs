use inventory_core::inventory::ScopeOutcome;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::iac::cloudformation_ingest) enum PageOrderViolation {
    AfterTerminal,
    AfterFailure,
    RequestTokenMismatch,
}

#[cfg_attr(flux, flux::sig(fn(terminal_seen: bool, failed_seen: bool, token_matches: bool, is_failed_page: bool, is_last_page: bool) -> Option<PageOrderViolation>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match (terminal_seen, failed_seen, token_matches, is_failed_page, is_last_page) {
        (true, _, _, _, _) => result is Some
            && result->Some_0 == PageOrderViolation::AfterTerminal,
        (false, _, false, _, _) => result is Some
            && result->Some_0 == PageOrderViolation::RequestTokenMismatch,
        (false, true, true, _, _) => result is Some
            && result->Some_0 == PageOrderViolation::AfterFailure,
        (false, false, true, true, false) => result is Some
            && result->Some_0 == PageOrderViolation::AfterFailure,
        (false, false, true, _, _) => result is None,
    },
))]
pub(in crate::iac::cloudformation_ingest) fn page_order_violation(
    terminal_seen: bool,
    failed_seen: bool,
    token_matches: bool,
    is_failed_page: bool,
    is_last_page: bool,
) -> Option<PageOrderViolation> {
    match (
        terminal_seen,
        token_matches,
        failed_seen,
        is_failed_page,
        is_last_page,
    ) {
        (true, ..) => Some(PageOrderViolation::AfterTerminal),
        (false, false, ..) => Some(PageOrderViolation::RequestTokenMismatch),
        (false, true, true, ..) => Some(PageOrderViolation::AfterFailure),
        (false, true, false, true, false) => Some(PageOrderViolation::AfterFailure),
        (false, true, false, ..) => None,
    }
}

#[cfg_attr(flux, flux::sig(fn(parsed_terminal: bool, terminal_claim: bool) -> bool[parsed_terminal == terminal_claim]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (parsed_terminal == terminal_claim),
))]
pub(in crate::iac::cloudformation_ingest) fn terminal_evidence_matches(
    parsed_terminal: bool,
    terminal_claim: bool,
) -> bool {
    parsed_terminal == terminal_claim
}

#[cfg_attr(flux, flux::sig(fn(page_count: usize, terminal: bool, failed: bool) -> bool[page_count > 0 && terminal && !failed]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures
    complete == (page_count > 0 && terminal && !failed),
))]
fn complete_page_set(page_count: usize, terminal: bool, failed: bool) -> bool {
    page_count > 0 && terminal && !failed
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (evidence_count == 0) ==> result == ScopeOutcome::Unobserved,
    (evidence_count > 0 && failed) ==> result == ScopeOutcome::Failed,
    (evidence_count > 0 && !failed && terminal) ==> result == ScopeOutcome::Complete,
    (evidence_count > 0 && !failed && !terminal) ==> result == ScopeOutcome::Partial,
))]
pub(in crate::iac::cloudformation_ingest) fn page_set_coverage(
    evidence_count: usize,
    terminal: bool,
    failed: bool,
) -> ScopeOutcome {
    if evidence_count == 0 {
        return ScopeOutcome::Unobserved;
    }
    if failed {
        return ScopeOutcome::Failed;
    }
    if complete_page_set(evidence_count, terminal, failed) {
        return ScopeOutcome::Complete;
    }
    ScopeOutcome::Partial
}
