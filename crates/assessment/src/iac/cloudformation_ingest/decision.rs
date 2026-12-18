#[cfg(inventory_verus)]
use inventory_core::inventory::ScopeOutcome;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    use inventory_core::inventory::Region;
    use super::{CloudFormationSnapshotPageSet, SnapshotPageEvidence, StackListPage};
    use super::super::cloudformation_stack::stack_page_matches_response;
    use super::PageTerminalEvidence;
    use super::decision_core::{page_set_coverage, terminal_evidence_matches};

    open spec fn is_successful_page<'a>(item: SnapshotPageEvidence<'a>) -> bool {
        match item {
            SnapshotPageEvidence::Succeeded { .. } => true,
            SnapshotPageEvidence::Failed { .. } => false,
        }
    }

    open spec fn is_terminal_claim<'a>(item: SnapshotPageEvidence<'a>) -> bool {
        match item {
            SnapshotPageEvidence::Succeeded { terminal, .. } => terminal == PageTerminalEvidence::Terminal,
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

#[path = "decision_core.rs"]
mod decision_core;
pub(super) use decision_core::{
    PageOrderViolation, page_order_violation, page_set_coverage, terminal_evidence_matches,
};
