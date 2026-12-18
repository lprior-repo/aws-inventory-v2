use inventory_core::inventory::ScopeOutcome;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    use inventory_core::inventory::Region;
    use super::{CloudFormationSnapshotPageSet, SnapshotPageEvidence, StackListPage};
    use super::super::cloudformation_stack::stack_page_matches_response;

    open spec fn is_successful_page<'a>(item: SnapshotPageEvidence<'a>) -> bool {
        match item {
            SnapshotPageEvidence::Succeeded { .. } => true,
            SnapshotPageEvidence::Failed { .. } => false,
        }
    }

    open spec fn is_terminal_claim<'a>(item: SnapshotPageEvidence<'a>) -> bool {
        match item {
            SnapshotPageEvidence::Succeeded { terminal, .. } => terminal == super::PageTerminalEvidence::Terminal,
            SnapshotPageEvidence::Failed { .. } => false,
        }
    }

    open spec fn is_failed_page<'a>(item: SnapshotPageEvidence<'a>) -> bool {
        match item {
            SnapshotPageEvidence::Succeeded { .. } => false,
            SnapshotPageEvidence::Failed { .. } => true,
        }
    }

    pub(super) open spec fn parsed_page_publication<'a>(
        evidence: Seq<SnapshotPageEvidence<'a>>,
        end: int,
        pages: Seq<StackListPage>,
        region: &Region,
    ) -> bool {
        0 <= end <= evidence.len()
            && (pages.len() as int == end
                || (0 <= pages.len() < evidence.len()
                    && pages.len() as int + 1 == end
                    && is_failed_page(evidence[pages.len() as int])))
            && forall |j:int| 0 <= j < pages.len()
                ==> (is_successful_page(evidence[j])
                    && match evidence[j] {
                        SnapshotPageEvidence::Succeeded { response, .. } =>
                            stack_page_matches_response(response, region, &pages[j]),
                        SnapshotPageEvidence::Failed { .. } => false,
                    })
    }

    pub(super) open spec fn terminal_page_matches<'a>(
        evidence: Seq<SnapshotPageEvidence<'a>>,
        end: int,
        terminal_page: Option<usize>,
    ) -> bool {
        match terminal_page {
            None => forall |i:int| 0 <= i < end ==> !is_terminal_claim(evidence[i]),
            Some(page) => 0 <= page < end && page as int + 1 == end
                && is_terminal_claim(evidence[page as int])
                && forall |i:int| 0 <= i < end && is_terminal_claim(evidence[i])
                    ==> i == page as int,
        }
    }

    pub(super) open spec fn failed_page_matches<'a>(
        evidence: Seq<SnapshotPageEvidence<'a>>,
        end: int,
        failed_page: Option<usize>,
    ) -> bool {
        match failed_page {
            None => forall |i:int| 0 <= i < end ==> !is_failed_page(evidence[i]),
            Some(page) => 0 <= page < end && page as int + 1 == end
                && is_failed_page(evidence[page as int])
                && forall |i:int| 0 <= i < end && is_failed_page(evidence[i])
                    ==> i == page as int,
        }
    }

    pub(super) open spec fn page_set_preserves_parsed_pages<'a>(
        page_set: CloudFormationSnapshotPageSet,
        evidence: Option<&[SnapshotPageEvidence<'a>]>,
    ) -> bool {
        match evidence {
            None => page_set.evidence_count == 0 && page_set.pages@.len() == 0
                && parsed_page_publication(Seq::empty(), 0, page_set.pages@, &page_set.region)
                && page_set.terminal_page is None && page_set.failed_page is None
                && page_set.coverage == ScopeOutcome::Unobserved,
            Some(items) => {
                let sequence = items@;
                page_set.evidence_count == sequence.len()
                    && parsed_page_publication(
                        sequence,
                        sequence.len(),
                        page_set.pages@,
                        &page_set.region,
                    )
                    && terminal_page_matches(sequence, sequence.len(), page_set.terminal_page)
                    && failed_page_matches(sequence, sequence.len(), page_set.failed_page)
                    && page_set.coverage == page_set_coverage(
                        sequence.len() as usize,
                        page_set.terminal_page is Some,
                        page_set.failed_page is Some,
                    )
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PageOrderViolation {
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
pub(super) fn page_order_violation(
    terminal_seen: bool,
    failed_seen: bool,
    token_matches: bool,
    is_failed_page: bool,
    is_last_page: bool,
) -> Option<PageOrderViolation> {
    if terminal_seen {
        Some(PageOrderViolation::AfterTerminal)
    } else if !token_matches {
        Some(PageOrderViolation::RequestTokenMismatch)
    } else if failed_seen || (is_failed_page && !is_last_page) {
        Some(PageOrderViolation::AfterFailure)
    } else {
        None
    }
}

#[cfg_attr(flux, flux::sig(fn(parsed_terminal: bool, terminal_claim: bool) -> bool[parsed_terminal == terminal_claim]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (parsed_terminal == terminal_claim),
))]
pub(super) fn terminal_evidence_matches(parsed_terminal: bool, terminal_claim: bool) -> bool {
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
pub(super) fn page_set_coverage(
    evidence_count: usize,
    terminal: bool,
    failed: bool,
) -> ScopeOutcome {
    if evidence_count == 0 {
        ScopeOutcome::Unobserved
    } else if failed {
        ScopeOutcome::Failed
    } else if complete_page_set(evidence_count, terminal, failed) {
        ScopeOutcome::Complete
    } else {
        ScopeOutcome::Partial
    }
}
