use super::{
    CoverageState, MAX_STACK_LIST_PAGES, MAX_STACK_LIST_RECORDS, PaginationOutcome, StackCoverage,
    StackListEvidence, classify_stack_coverage, classify_stack_list_summary,
};
use crate::iac::cloudformation_ingest::{
    CloudFormationIngestError, CloudFormationSnapshotPageSet, SnapshotPageEvidence,
};
use crate::iac::cloudformation_stack::{
    StackParseError, StackRecord, parse_stack_list_with_budget, valid_capture_region,
};
use inventory_core::inventory::{Region, ScopeOutcome};
use serde_json::Value;
use std::collections::HashSet;

pub enum StackListSourceError<E> {
    Request(E),
    Interrupted,
}

pub enum StackListCaptureFailure<E> {
    Request(E),
    Interrupted,
    InvalidResponse(StackParseError),
    InvalidRegion,
    InvalidEvidence,
    RepeatedToken,
    PageLimit,
    RecordLimit,
    Allocation,
}

pub struct StackListPublication<'a, E> {
    coverage: StackCoverage<'a>,
    pages: Vec<Vec<StackRecord>>,
    failure: Option<StackListCaptureFailure<E>>,
}

impl<'a, E> StackListPublication<'a, E> {
    pub fn coverage(&self) -> &StackCoverage<'a> {
        &self.coverage
    }

    pub fn records(&self) -> impl Iterator<Item = &StackRecord> + '_ {
        self.pages.iter().flat_map(|page| page.iter())
    }

    pub fn failure(&self) -> Option<&StackListCaptureFailure<E>> {
        self.failure.as_ref()
    }
}

pub struct SnapshotStackListPublication {
    region: Region,
    snapshot: Option<CloudFormationSnapshotPageSet>,
    failure: Option<CloudFormationIngestError>,
}

impl SnapshotStackListPublication {
    #[must_use]
    pub fn new(region: Region) -> Self {
        Self {
            region,
            snapshot: None,
            failure: None,
        }
    }

    pub fn replace_evidence(&mut self, evidence: Option<&[SnapshotPageEvidence<'_>]>) {
        match CloudFormationSnapshotPageSet::from_evidence(self.region.clone(), evidence) {
            Ok(snapshot) => {
                self.snapshot = Some(snapshot);
                self.failure = None;
            }
            Err(error) => {
                self.snapshot = None;
                self.failure = Some(error);
            }
        }
    }

    #[must_use]
    pub fn coverage(&self) -> StackCoverage<'_> {
        let region = &self.region;
        match self.snapshot.as_ref() {
            Some(snapshot) if snapshot.coverage() == ScopeOutcome::Unobserved => {
                classify_stack_coverage(region, StackListEvidence::NotRequested)
            }
            Some(snapshot) if snapshot.coverage() == ScopeOutcome::Complete => {
                classify_stack_list_summary(
                    region,
                    PaginationOutcome::Exhausted,
                    bounded_summary_count(snapshot.evidence_count()),
                    bounded_summary_count(snapshot.stacks().count()),
                )
            }
            Some(snapshot) if snapshot.coverage() == ScopeOutcome::Failed => {
                classify_stack_coverage(region, StackListEvidence::Failed)
            }
            Some(snapshot) => classify_stack_list_summary(
                region,
                PaginationOutcome::Truncated,
                bounded_summary_count(snapshot.evidence_count()),
                bounded_summary_count(snapshot.stacks().count()),
            ),
            None if self.failure.is_some() => {
                classify_stack_coverage(region, StackListEvidence::Failed)
            }
            None => classify_stack_coverage(region, StackListEvidence::NotRequested),
        }
    }

    pub fn records(&self) -> impl Iterator<Item = &StackRecord> + '_ {
        self.snapshot.iter().flat_map(|snapshot| snapshot.stacks())
    }

    #[must_use]
    pub fn snapshot(&self) -> Option<&CloudFormationSnapshotPageSet> {
        self.snapshot.as_ref()
    }

    #[must_use]
    pub fn failure(&self) -> Option<&CloudFormationIngestError> {
        self.failure.as_ref()
    }
}

fn bounded_summary_count(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

pub fn capture_stack_list<'a, E, F>(region: &'a Region, mut fetch: F) -> StackListPublication<'a, E>
where
    F: FnMut(Option<&str>) -> Result<Value, StackListSourceError<E>>,
{
    if !valid_capture_region(region) {
        return failed(region, 0, StackListCaptureFailure::InvalidRegion);
    }

    let mut pages = Vec::new();
    let mut record_count = 0u32;
    let mut used = HashSet::new();
    let mut cursor: Option<String> = None;

    for page_count in 1..=MAX_STACK_LIST_PAGES {
        let response = match fetch(cursor.as_deref()) {
            Ok(response) => response,
            Err(StackListSourceError::Request(error)) => {
                return failed(
                    region,
                    page_count.saturating_sub(1),
                    StackListCaptureFailure::Request(error),
                );
            }
            Err(StackListSourceError::Interrupted) => {
                return failed(
                    region,
                    page_count.saturating_sub(1),
                    StackListCaptureFailure::Interrupted,
                );
            }
        };

        let available = MAX_STACK_LIST_RECORDS.saturating_sub(record_count);
        let budget = usize::try_from(available).unwrap_or(usize::MAX);
        let page = match parse_stack_list_with_budget(&response, region.clone(), budget) {
            Ok(Some(page)) => page,
            Ok(None) => return failed(region, page_count, StackListCaptureFailure::RecordLimit),
            Err(error) => {
                return failed(
                    region,
                    page_count,
                    StackListCaptureFailure::InvalidResponse(error),
                );
            }
        };
        let Ok(page_record_count) = u32::try_from(page.records().len()) else {
            return failed(region, page_count, StackListCaptureFailure::RecordLimit);
        };
        record_count = record_count.saturating_add(page_record_count);
        let (records, next) = page.into_parts();
        if !records.is_empty() {
            if pages.try_reserve(1).is_err() {
                return failed(region, page_count, StackListCaptureFailure::Allocation);
            }
            pages.push(records);
        }
        if let Some(token) = next {
            if let Some(previous) = cursor.take() {
                if used.try_reserve(1).is_err() {
                    return failed(region, page_count, StackListCaptureFailure::Allocation);
                }
                used.insert(previous);
            }
            if used.contains(&token) {
                return failed(region, page_count, StackListCaptureFailure::RepeatedToken);
            }
            cursor = Some(token);
        } else {
            let coverage = classify_stack_list_summary(
                region,
                PaginationOutcome::Exhausted,
                page_count,
                record_count,
            );
            if coverage.state() != CoverageState::Complete {
                return failed(region, page_count, StackListCaptureFailure::InvalidEvidence);
            }
            return StackListPublication {
                coverage,
                pages,
                failure: None,
            };
        }
    }
    failed(
        region,
        MAX_STACK_LIST_PAGES,
        StackListCaptureFailure::PageLimit,
    )
}

fn failed<'a, E>(
    region: &'a Region,
    pages: u32,
    failure: StackListCaptureFailure<E>,
) -> StackListPublication<'a, E> {
    let coverage = if matches!(&failure, StackListCaptureFailure::Request(_)) {
        classify_stack_coverage(region, StackListEvidence::Failed)
    } else {
        classify_stack_list_summary(region, PaginationOutcome::Truncated, pages, 0)
    };
    StackListPublication {
        coverage,
        pages: Vec::new(),
        failure: Some(failure),
    }
}
