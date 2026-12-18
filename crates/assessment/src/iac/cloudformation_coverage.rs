use crate::evidence::fact::{CoverageClass, ReasonCode};
use crate::iac::cloudformation_stack::{StackRecord, valid_capture_region};
use inventory_core::inventory::Region;

mod decision;
mod publication;

const _: () = assert!(
    decision::PAGE_CAPACITY == 18_724
        && crate::iac::cloudformation_stack::MAX_STACKS_PER_RESPONSE == 18_724
);

pub use decision::{CoverageState, MAX_STACK_LIST_PAGES, MAX_STACK_LIST_RECORDS};
use decision::{PAGINATION_EXHAUSTED, PAGINATION_TRUNCATED, PAGINATION_UNKNOWN, REQUEST_SUCCEEDED};
pub use publication::{
    SnapshotStackListPublication, StackListCaptureFailure, StackListPublication,
    StackListSourceError, capture_stack_list,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PaginationOutcome {
    Unknown,
    Exhausted,
    Truncated,
}

#[derive(Clone, Copy, Debug)]
pub enum StackListEvidence<'a> {
    NotRequested,
    Failed,
    Succeeded {
        pagination: PaginationOutcome,
        pages: u32,
        stacks: &'a [StackRecord],
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StackCoverage<'a> {
    region: &'a Region,
    state: CoverageState,
    coverage_class: CoverageClass,
    reason_code: ReasonCode,
}

impl StackCoverage<'_> {
    pub fn region(&self) -> &Region {
        self.region
    }

    pub fn state(&self) -> CoverageState {
        self.state
    }

    pub fn coverage_class(&self) -> CoverageClass {
        self.coverage_class
    }

    pub fn reason_code(&self) -> ReasonCode {
        self.reason_code
    }
}

pub fn classify_stack_coverage<'a>(
    region: &'a Region,
    evidence: StackListEvidence<'_>,
) -> StackCoverage<'a> {
    coverage_for_decision(region, decide_evidence(region, evidence))
}

fn coverage_for_decision<'a>(
    region: &'a Region,
    decision: decision::Decision,
) -> StackCoverage<'a> {
    let (state, coverage_class, reason_code) = decision::taxonomy(decision);
    StackCoverage {
        region,
        state,
        coverage_class,
        reason_code,
    }
}

fn classify_stack_list_summary(
    region: &Region,
    pagination: PaginationOutcome,
    pages: u32,
    records: u32,
) -> StackCoverage<'_> {
    let pagination = match pagination {
        PaginationOutcome::Unknown => PAGINATION_UNKNOWN,
        PaginationOutcome::Exhausted => PAGINATION_EXHAUSTED,
        PaginationOutcome::Truncated => PAGINATION_TRUNCATED,
    };
    let regions_match = valid_capture_region(region);
    let decision = decision::decide(REQUEST_SUCCEEDED, pagination, pages, records, regions_match);
    coverage_for_decision(region, decision)
}

fn decide_evidence(region: &Region, evidence: StackListEvidence<'_>) -> decision::Decision {
    let (request, pagination, pages, stacks) = match evidence {
        StackListEvidence::NotRequested => {
            (decision::REQUEST_ABSENT, PAGINATION_UNKNOWN, 0, &[][..])
        }
        StackListEvidence::Failed => (decision::REQUEST_FAILED, PAGINATION_UNKNOWN, 0, &[][..]),
        StackListEvidence::Succeeded {
            pagination,
            pages,
            stacks,
        } => {
            let pagination = match pagination {
                PaginationOutcome::Unknown => PAGINATION_UNKNOWN,
                PaginationOutcome::Exhausted => PAGINATION_EXHAUSTED,
                PaginationOutcome::Truncated => PAGINATION_TRUNCATED,
            };
            (REQUEST_SUCCEEDED, pagination, pages, stacks)
        }
    };
    let stack_count = u32::try_from(stacks.len()).unwrap_or(u32::MAX);
    let within_bounds = pages <= MAX_STACK_LIST_PAGES
        && stack_count <= MAX_STACK_LIST_RECORDS
        && stack_count <= pages.saturating_mul(decision::PAGE_CAPACITY);
    let regions_match = within_bounds
        && request == REQUEST_SUCCEEDED
        && valid_capture_region(region)
        && (stacks.is_empty() || stacks.iter().all(|stack| stack.region() == region));
    decision::decide(request, pagination, pages, stack_count, regions_match)
}

#[cfg(kani)]
mod verification {
    use super::{CoverageState, PaginationOutcome, StackListEvidence, classify_stack_coverage};
    use crate::evidence::fact::{CoverageClass, ReasonCode};
    use inventory_core::inventory::Region;

    #[kani::proof]
    #[kani::unwind(12)]
    fn no_request_evidence_is_unobserved() {
        let region = Region::parse("us-east-1");
        assert!(region.is_ok());
        let Ok(region) = region else { return };
        let result = classify_stack_coverage(&region, StackListEvidence::NotRequested);
        kani::cover!(result.state() == CoverageState::Unobserved);
        assert_eq!(result.state(), CoverageState::Unobserved);
        assert_eq!(result.coverage_class(), CoverageClass::NoCoverage);
        assert_eq!(result.reason_code(), ReasonCode::FieldAbsent);

        let no_stacks = [];
        let complete = classify_stack_coverage(
            &region,
            StackListEvidence::Succeeded {
                pagination: PaginationOutcome::Exhausted,
                pages: 1,
                stacks: &no_stacks,
            },
        );
        let failed = classify_stack_coverage(&region, StackListEvidence::Failed);
        let truncated = classify_stack_coverage(
            &region,
            StackListEvidence::Succeeded {
                pagination: PaginationOutcome::Truncated,
                pages: 1,
                stacks: &no_stacks,
            },
        );
        assert_eq!(complete.state(), CoverageState::Complete);
        assert_eq!(complete.coverage_class(), CoverageClass::Fresh);
        assert_eq!(complete.reason_code(), ReasonCode::None);
        assert_eq!(failed.state(), CoverageState::Failed);
        assert_eq!(failed.coverage_class(), CoverageClass::Unreadable);
        assert_eq!(failed.reason_code(), ReasonCode::SourceUnreadable);
        assert_eq!(truncated.state(), CoverageState::Failed);
        assert_eq!(truncated.coverage_class(), CoverageClass::Partial);
        assert_eq!(truncated.reason_code(), ReasonCode::PartialCoverage);
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn successful_exhausted_empty_listing_is_complete_but_unknown_empty_page_is_not() {
        let region = Region::parse("us-east-1");
        assert!(region.is_ok());
        let Ok(region) = region else { return };
        let no_stacks = [];
        let exhausted = classify_stack_coverage(
            &region,
            StackListEvidence::Succeeded {
                pagination: PaginationOutcome::Exhausted,
                pages: 1,
                stacks: &no_stacks,
            },
        );
        let unknown = classify_stack_coverage(
            &region,
            StackListEvidence::Succeeded {
                pagination: PaginationOutcome::Unknown,
                pages: 1,
                stacks: &no_stacks,
            },
        );
        let zero_pages = classify_stack_coverage(
            &region,
            StackListEvidence::Succeeded {
                pagination: PaginationOutcome::Exhausted,
                pages: 0,
                stacks: &no_stacks,
            },
        );
        kani::cover!(exhausted.state() == CoverageState::Complete);
        kani::cover!(unknown.state() == CoverageState::Failed);
        assert_eq!(exhausted.state(), CoverageState::Complete);
        assert_eq!(unknown.state(), CoverageState::Failed);
        assert_eq!(unknown.coverage_class(), CoverageClass::Partial);
        assert_eq!(unknown.reason_code(), ReasonCode::PartialCoverage);
        assert_eq!(zero_pages.state(), CoverageState::Failed);
        assert_eq!(zero_pages.coverage_class(), CoverageClass::Partial);
        assert_eq!(zero_pages.reason_code(), ReasonCode::PartialCoverage);
    }
}
