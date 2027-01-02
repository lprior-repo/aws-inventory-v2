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

fn fetch_failure<E>(error: StackListSourceError<E>) -> StackListCaptureFailure<E> {
    match error {
        StackListSourceError::Request(cause) => StackListCaptureFailure::Request(cause),
        StackListSourceError::Interrupted => StackListCaptureFailure::Interrupted,
    }
}

fn bounded_summary_count(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

impl StagedListing {
    fn exhausted<'a>(&self, region: &'a Region, page_count: u32) -> Option<StackCoverage<'a>> {
        if self.cursor.is_some() {
            return None;
        }
        Some(classify_stack_list_summary(
            region,
            PaginationOutcome::Exhausted,
            page_count,
            self.record_count,
        ))
    }
}

pub fn capture_stack_list<'a, E, F>(region: &'a Region, mut fetch: F) -> StackListPublication<'a, E>
where
    F: FnMut(Option<&str>) -> Result<Value, StackListSourceError<E>>,
{
    if !valid_capture_region(region) {
        return failed(region, 0, StackListCaptureFailure::InvalidRegion);
    }
    let mut staged = StagedListing::default();
    for page_count in 1..=MAX_STACK_LIST_PAGES {
        let response = match fetch(staged.cursor.as_deref()) {
            Ok(response) => response,
            Err(error) => {
                return failed(region, page_count.saturating_sub(1), fetch_failure(error));
            }
        };
        if let Err(failure) = staged.accept(region, &response) {
            return failed(region, page_count, failure);
        }
        let Some(coverage) = staged.exhausted(region, page_count) else {
            continue;
        };
        return finish_stack_list(region, page_count, coverage, staged.pages);
    }
    failed(
        region,
        MAX_STACK_LIST_PAGES,
        StackListCaptureFailure::PageLimit,
    )
}

fn finish_stack_list<'a, E>(
    region: &'a Region,
    page_count: u32,
    coverage: StackCoverage<'a>,
    pages: Vec<Vec<StackRecord>>,
) -> StackListPublication<'a, E> {
    if coverage.state() != CoverageState::Complete {
        return failed(region, page_count, StackListCaptureFailure::InvalidEvidence);
    }
    StackListPublication {
        coverage,
        pages,
        failure: None,
    }
}

#[derive(Default)]
struct StagedListing {
    pages: Vec<Vec<StackRecord>>,
    record_count: u32,
    cursor: Option<String>,
    used: HashSet<String>,
}

impl StagedListing {
    fn accept<E>(
        &mut self,
        region: &Region,
        response: &Value,
    ) -> Result<(), StackListCaptureFailure<E>> {
        let remaining = MAX_STACK_LIST_RECORDS
            .checked_sub(self.record_count)
            .ok_or(StackListCaptureFailure::RecordLimit)?;
        let available =
            usize::try_from(remaining).map_err(|_| StackListCaptureFailure::RecordLimit)?;
        let page = parse_stack_list_with_budget(response, region, available)
            .map_err(StackListCaptureFailure::InvalidResponse)?
            .ok_or(StackListCaptureFailure::RecordLimit)?;
        let (records, next) = page.into_parts();
        let added =
            u32::try_from(records.len()).map_err(|_| StackListCaptureFailure::RecordLimit)?;
        let total = self
            .record_count
            .checked_add(added)
            .filter(|count| *count <= MAX_STACK_LIST_RECORDS)
            .ok_or(StackListCaptureFailure::RecordLimit)?;
        if let Some(token) = &next {
            if self.cursor.as_ref() == Some(token) || self.used.contains(token) {
                return Err(StackListCaptureFailure::RepeatedToken);
            }
            if self.cursor.is_some() {
                self.used
                    .try_reserve(1)
                    .map_err(|_| StackListCaptureFailure::Allocation)?;
            }
        }
        if !records.is_empty() {
            self.pages
                .try_reserve(1)
                .map_err(|_| StackListCaptureFailure::Allocation)?;
            self.pages.push(records);
        }
        if next.is_some()
            && let Some(previous) = self.cursor.take()
        {
            self.used.insert(previous);
        }
        self.cursor = next;
        self.record_count = total;
        Ok(())
    }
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
