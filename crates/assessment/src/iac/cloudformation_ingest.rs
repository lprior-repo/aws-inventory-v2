#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

use inventory_core::inventory::{Region, ScopeOutcome};
use serde_json::Value;
use thiserror::Error;

use super::cloudformation_stack::{
    MAX_STACKS_PER_RESPONSE, StackListPage, StackParseError, StackRecord, parse_next_token,
    parse_stack_list_response,
};

mod decision;
use decision::page_set_coverage;
#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod bounded_retention_tests {
    use super::{
        CloudFormationIngestError, CloudFormationSnapshotPageSet,
        MAX_CLOUDFORMATION_SNAPSHOT_STACKS, PageTerminalEvidence, SnapshotPageEvidence,
        StackParseError,
    };
    use crate::iac::cloudformation_coverage::{
        CoverageState, StackListCaptureFailure, StackListSourceError, capture_stack_list,
    };
    use inventory_core::inventory::{Region, ScopeOutcome};
    use serde_json::{Value, json};

    const STACK_ID: &str = "arn:aws:cloudformation:us-east-1:000000000000:stack/a/b";

    fn build_responses(stack_counts: &[usize]) -> Vec<Value> {
        stack_counts
            .iter()
            .enumerate()
            .map(|(index, count)| {
                let summaries: Vec<Value> = (0..*count)
                    .map(|_| {
                        json!({
                            "StackId": STACK_ID,
                            "StackStatus": "CREATE_COMPLETE"
                        })
                    })
                    .collect();
                let mut response = json!({"StackSummaries": summaries});
                if index + 1 < stack_counts.len() {
                    response["NextToken"] = Value::String(format!("next-{index}"));
                }
                response
            })
            .collect()
    }

    fn build_evidence(responses: &[Value]) -> Vec<SnapshotPageEvidence<'_>> {
        responses
            .iter()
            .enumerate()
            .map(|(index, response)| SnapshotPageEvidence::Succeeded {
                request_token: index
                    .checked_sub(1)
                    .and_then(|previous| responses.get(previous))
                    .and_then(|page| page.get("NextToken"))
                    .and_then(Value::as_str),
                response,
                terminal: if index + 1 == responses.len() {
                    PageTerminalEvidence::Terminal
                } else {
                    PageTerminalEvidence::MorePages
                },
            })
            .collect()
    }

    #[test]
    fn first_page_failure_reports_failed_coverage_without_stacks()
    -> Result<(), Box<dyn std::error::Error>> {
        let evidence = [SnapshotPageEvidence::Failed {
            request_token: None,
        }];
        let region = Region::parse("us-east-1")?;
        let page_set = CloudFormationSnapshotPageSet::from_evidence(region, Some(&evidence))?;

        assert_eq!(page_set.coverage(), ScopeOutcome::Failed);
        assert_eq!(page_set.failed_page(), Some(0));
        assert_eq!(page_set.terminal_page(), None);
        assert!(page_set.pages().is_empty());
        assert_eq!(page_set.stacks().count(), 0);
        Ok(())
    }

    #[test]
    fn oversized_next_token_is_rejected_by_the_stack_parser()
    -> Result<(), Box<dyn std::error::Error>> {
        let response = json!({
            "StackSummaries": [],
            "NextToken": "x".repeat(4097),
        });
        let evidence = [SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &response,
            terminal: PageTerminalEvidence::MorePages,
        }];
        let region = Region::parse("us-east-1")?;

        assert!(matches!(
            CloudFormationSnapshotPageSet::from_evidence(region, Some(&evidence)),
            Err(CloudFormationIngestError::InvalidPage {
                page: 0,
                source: StackParseError::InvalidNextToken,
            })
        ));

        let malformed_response = json!({"StackSummaries": [], "NextToken": 7});
        let malformed_evidence = [SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &malformed_response,
            terminal: PageTerminalEvidence::MorePages,
        }];
        let parsed_region = Region::parse("us-east-1")?;
        assert!(matches!(
            CloudFormationSnapshotPageSet::from_evidence(parsed_region, Some(&malformed_evidence)),
            Err(CloudFormationIngestError::InvalidPage {
                page: 0,
                source: StackParseError::InvalidNextToken,
            })
        ));
        Ok(())
    }

    #[test]
    fn cursor_limit_counts_scalars_independently_of_utf8_width() {
        for scalar in ["t", "é", "雪", "🦀"] {
            for length in [0, 1, 255, 256, 257, 512, 1023, 1024, 1025, 4097] {
                let input = Value::String(scalar.repeat(length));
                let parsed = super::parse_next_token(Some(&input));
                if (1..=1024).contains(&length) {
                    assert_eq!(parsed, Ok(input.as_str()));
                } else {
                    assert_eq!(parsed, Err(StackParseError::InvalidNextToken));
                }
            }
        }
    }

    #[test]
    fn invalid_tokens_never_enter_cycle_detection() -> Result<(), Box<dyn std::error::Error>> {
        let region = Region::parse("us-east-1")?;
        for token in ["a".repeat(1025), "é".repeat(1025), "🦀".repeat(1025)] {
            let page = json!({"StackSummaries": [], "NextToken": token});
            let terminal = json!({"StackSummaries": []});
            let responses = [
                page,
                json!({"StackSummaries": [], "NextToken": token}),
                terminal,
            ];
            let evidence = build_evidence(&responses);
            assert_eq!(
                CloudFormationSnapshotPageSet::from_evidence(
                    Region::parse("us-east-1")?,
                    Some(&evidence),
                ),
                Err(CloudFormationIngestError::InvalidPage {
                    page: 0,
                    source: StackParseError::InvalidNextToken,
                })
            );
            let mut pages = responses.into_iter();
            let live = capture_stack_list::<(), _>(&region, |_| {
                pages.next().ok_or(StackListSourceError::Interrupted)
            });
            assert_eq!(pages.len(), 2);
            assert!(matches!(
                live.failure(),
                Some(StackListCaptureFailure::InvalidResponse(
                    StackParseError::InvalidNextToken
                ))
            ));
            assert_eq!(live.coverage().state(), CoverageState::Failed);
            assert_eq!(live.records().next(), None);
        }
        Ok(())
    }

    #[test]
    fn live_and_replay_stop_at_the_first_cycle() -> Result<(), Box<dyn std::error::Error>> {
        let region = Region::parse("us-east-1")?;
        for (length, repeated) in [(1, 0), (2, 1), (16, 8), (127, 0), (127, 63), (127, 126)] {
            let tokens = (0..length)
                .map(|index| format!("token-{index}"))
                .collect::<Vec<_>>();
            let duplicate = tokens.get(repeated).ok_or("missing repeated cursor")?;
            let responses = tokens
                .iter()
                .chain(std::iter::once(duplicate))
                .map(|token| {
                    json!({
                        "StackSummaries": [{"StackId": STACK_ID, "StackStatus": "CREATE_COMPLETE"}],
                        "NextToken": token
                    })
                })
                .chain(std::iter::once(json!({"StackSummaries": []})))
                .collect::<Vec<_>>();
            let evidence = build_evidence(&responses);
            assert_eq!(
                CloudFormationSnapshotPageSet::from_evidence(
                    Region::parse("us-east-1")?,
                    Some(&evidence),
                ),
                Err(CloudFormationIngestError::RepeatedNextToken)
            );
            let mut expected = std::iter::once(None).chain(tokens.iter().map(|s| Some(s.as_str())));
            let mut pages = responses.into_iter();
            let live = capture_stack_list::<(), _>(&region, |cursor| {
                assert_eq!(expected.next(), Some(cursor));
                pages.next().ok_or(StackListSourceError::Interrupted)
            });
            assert_eq!(expected.next(), None);
            assert_eq!(pages.len(), 1);
            assert_eq!(live.coverage().state(), CoverageState::Failed);
            assert_eq!(live.records().next(), None);
            assert!(matches!(
                live.failure(),
                Some(StackListCaptureFailure::RepeatedToken)
            ));
        }
        Ok(())
    }

    #[test]
    fn maximum_opaque_tokens_round_trip_in_live_and_replayed_pages()
    -> Result<(), Box<dyn std::error::Error>> {
        let region = Region::parse("us-east-1")?;
        for token in [
            "a".repeat(1024),
            "a".repeat(1023) + "é",
            "é".repeat(1024),
            "🦀".repeat(1024),
        ] {
            let mut responses = build_responses(&[0, 1]);
            let first = responses.first_mut().ok_or("missing first page")?;
            first["NextToken"] = json!(token);
            let evidence = build_evidence(&responses);
            let replay = CloudFormationSnapshotPageSet::from_evidence(
                Region::parse("us-east-1")?,
                Some(&evidence),
            )?;
            assert_eq!(replay.coverage(), ScopeOutcome::Complete);
            assert_eq!(replay.stacks().count(), 1);
            let mut pages = responses.into_iter();
            let mut expected = [None, Some(token.as_str())].into_iter();
            let live = capture_stack_list::<(), _>(&region, |cursor| {
                assert_eq!(expected.next(), Some(cursor));
                pages.next().ok_or(StackListSourceError::Interrupted)
            });
            assert_eq!(expected.next(), None);
            assert_eq!(live.coverage().state(), CoverageState::Complete);
            assert!(live.records().eq(replay.stacks()));
        }
        Ok(())
    }

    #[test]
    fn replay_checks_the_last_scalar_of_a_maximum_length_cursor()
    -> Result<(), Box<dyn std::error::Error>> {
        let prefix = "a".repeat(1023);
        let first = json!({"StackSummaries": [], "NextToken": format!("{prefix}é")});
        let last = json!({"StackSummaries": []});
        let wrong = format!("{prefix}è");
        let evidence = [
            SnapshotPageEvidence::Succeeded {
                request_token: None,
                response: &first,
                terminal: PageTerminalEvidence::MorePages,
            },
            SnapshotPageEvidence::Succeeded {
                request_token: Some(&wrong),
                response: &last,
                terminal: PageTerminalEvidence::Terminal,
            },
        ];
        assert_eq!(
            CloudFormationSnapshotPageSet::from_evidence(
                Region::parse("us-east-1")?,
                Some(&evidence)
            ),
            Err(CloudFormationIngestError::RequestTokenMismatch)
        );
        Ok(())
    }

    #[test]
    fn aggregate_stack_limit_accepts_its_boundary_and_rejects_one_more()
    -> Result<(), Box<dyn std::error::Error>> {
        let counts = vec![1000; MAX_CLOUDFORMATION_SNAPSHOT_STACKS / 1000];
        let responses = build_responses(&counts);
        let evidence = build_evidence(&responses);
        let region = Region::parse("us-east-1")?;
        let accepted = CloudFormationSnapshotPageSet::from_evidence(region, Some(&evidence))?;
        assert_eq!(
            accepted.stacks().count(),
            MAX_CLOUDFORMATION_SNAPSHOT_STACKS
        );
        assert_eq!(accepted.coverage(), ScopeOutcome::Complete);

        let mut over_limit_counts = counts;
        over_limit_counts.push(1);
        let over_limit_responses = build_responses(&over_limit_counts);
        let over_limit_evidence = build_evidence(&over_limit_responses);
        let parsed_region = Region::parse("us-east-1")?;
        assert!(matches!(
            CloudFormationSnapshotPageSet::from_evidence(parsed_region, Some(&over_limit_evidence)),
            Err(CloudFormationIngestError::TooManyStacks)
        ));
        Ok(())
    }

    #[test]
    fn retained_byte_limit_rejects_large_unknown_statuses_before_parsing()
    -> Result<(), Box<dyn std::error::Error>> {
        let counts = [1000; 5];
        let responses: Vec<Value> = counts
            .iter()
            .enumerate()
            .map(|(index, count)| {
                let summaries: Vec<Value> = (0..*count)
                    .map(|_| {
                        json!({
                            "StackId": STACK_ID,
                            "StackStatus": "X".repeat(1024)
                        })
                    })
                    .collect();
                let mut response = json!({"StackSummaries": summaries});
                if index + 1 < counts.len() {
                    response["NextToken"] = Value::String(format!("next-{index}"));
                }
                response
            })
            .collect();
        let evidence = build_evidence(&responses);
        let region = Region::parse("us-east-1")?;
        assert!(matches!(
            CloudFormationSnapshotPageSet::from_evidence(region, Some(&evidence)),
            Err(CloudFormationIngestError::RetainedDataLimitExceeded)
        ));
        Ok(())
    }

    #[test]
    fn repeated_tokens_never_publish_a_complete_snapshot() -> Result<(), Box<dyn std::error::Error>>
    {
        for tokens in [&["a", "a"][..], &["a", "b", "a"][..]] {
            let mut responses = tokens
                .iter()
                .map(|token| json!({"StackSummaries": [], "NextToken": token}))
                .collect::<Vec<_>>();
            responses.push(json!({"StackSummaries": []}));
            let evidence = build_evidence(&responses);
            assert_eq!(
                CloudFormationSnapshotPageSet::from_evidence(
                    Region::parse("us-east-1")?,
                    Some(&evidence),
                ),
                Err(CloudFormationIngestError::RepeatedNextToken)
            );
        }
        Ok(())
    }

    #[test]
    fn request_token_mismatch_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
        let responses = [
            json!({"StackSummaries": [], "NextToken": "next"}),
            json!({"StackSummaries": []}),
        ];
        let evidence = [
            SnapshotPageEvidence::Succeeded {
                request_token: None,
                response: &responses[0],
                terminal: PageTerminalEvidence::MorePages,
            },
            SnapshotPageEvidence::Succeeded {
                request_token: Some("wrong"),
                response: &responses[1],
                terminal: PageTerminalEvidence::Terminal,
            },
        ];
        let region = Region::parse("us-east-1")?;
        assert!(matches!(
            CloudFormationSnapshotPageSet::from_evidence(region, Some(&evidence)),
            Err(CloudFormationIngestError::RequestTokenMismatch)
        ));
        Ok(())
    }

    #[test]
    fn failed_page_must_be_the_last_evidence_entry() -> Result<(), Box<dyn std::error::Error>> {
        let evidence = [
            SnapshotPageEvidence::Failed {
                request_token: None,
            },
            SnapshotPageEvidence::Failed {
                request_token: None,
            },
        ];

        assert!(matches!(
            CloudFormationSnapshotPageSet::from_evidence(
                Region::parse("us-east-1")?,
                Some(&evidence)
            ),
            Err(CloudFormationIngestError::PageAfterFailure)
        ));
        Ok(())
    }

    #[test]
    fn successful_nonterminal_page_has_partial_coverage() -> Result<(), Box<dyn std::error::Error>>
    {
        let response = json!({"StackSummaries": [], "NextToken": "next"});
        let evidence = [SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &response,
            terminal: PageTerminalEvidence::MorePages,
        }];
        let region = Region::parse("us-east-1")?;
        let page_set = CloudFormationSnapshotPageSet::from_evidence(region, Some(&evidence))?;
        assert_eq!(page_set.coverage(), ScopeOutcome::Partial);
        assert_eq!(page_set.evidence_count(), 1);
        assert_eq!(page_set.terminal_page(), None);
        Ok(())
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_CLOUDFORMATION_SNAPSHOT_PAGES: usize = 1024;
pub const MAX_CLOUDFORMATION_SNAPSHOT_STACKS: usize = 10_000;
pub const MAX_CLOUDFORMATION_SNAPSHOT_RETAINED_BYTES: usize = 4 * 1024 * 1024;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageTerminalEvidence {
    Terminal,
    MorePages,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotPageEvidence<'a> {
    Succeeded {
        request_token: Option<&'a str>,
        response: &'a Value,
        terminal: PageTerminalEvidence,
    },
    Failed {
        request_token: Option<&'a str>,
    },
}

impl<'a> SnapshotPageEvidence<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    fn request_token(&self) -> Option<&'a str> {
        match self {
            Self::Succeeded { request_token, .. } | Self::Failed { request_token } => {
                *request_token
            }
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CloudFormationIngestError {
    #[error("CloudFormation snapshot has no page evidence")]
    EmptyPageSet,
    #[error("CloudFormation snapshot exceeds the page limit")]
    TooManyPages,
    #[error("CloudFormation snapshot exceeds the stack limit")]
    TooManyStacks,
    #[error("CloudFormation snapshot exceeds the retained-data limit")]
    RetainedDataLimitExceeded,
    #[error("CloudFormation snapshot page request token does not follow the previous page")]
    RequestTokenMismatch,
    #[error("CloudFormation snapshot repeats a pagination token")]
    RepeatedNextToken,
    #[error("CloudFormation snapshot page evidence is not consistent with the parsed next token")]
    TerminalEvidenceMismatch,
    #[error("CloudFormation snapshot region must be regional")]
    InvalidRegion,
    #[error("CloudFormation snapshot contains a page after terminal pagination evidence")]
    PageAfterTerminal,
    #[error("CloudFormation snapshot contains a page after a failed page")]
    PageAfterFailure,
    #[error("CloudFormation snapshot page {page} is invalid: {source}")]
    InvalidPage {
        page: usize,
        #[source]
        source: StackParseError,
    },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub struct CloudFormationSnapshotPageSet {
    region: Region,
    pages: Box<[StackListPage]>,
    evidence_count: usize,
    terminal_page: Option<usize>,
    failed_page: Option<usize>,
    coverage: ScopeOutcome,
}

fn page_parts(
    response: &Value,
    page: usize,
) -> Result<(&serde_json::Map<String, Value>, &[Value]), CloudFormationIngestError> {
    let object = response
        .as_object()
        .ok_or(CloudFormationIngestError::InvalidPage {
            page,
            source: StackParseError::NotObject,
        })?;
    let summaries = object
        .get("StackSummaries")
        .and_then(Value::as_array)
        .ok_or(CloudFormationIngestError::InvalidPage {
            page,
            source: StackParseError::MissingOrInvalidStackSummaries,
        })?;
    if summaries.len() > MAX_STACKS_PER_RESPONSE {
        return Err(CloudFormationIngestError::InvalidPage {
            page,
            source: StackParseError::TooManyStackSummaries,
        });
    }
    Ok((object, summaries))
}

fn add_retained_bytes(
    retained_bytes: usize,
    additional_bytes: usize,
) -> Result<usize, CloudFormationIngestError> {
    retained_bytes
        .checked_add(additional_bytes)
        .filter(|total| *total <= MAX_CLOUDFORMATION_SNAPSHOT_RETAINED_BYTES)
        .ok_or(CloudFormationIngestError::RetainedDataLimitExceeded)
}

fn preflight_page<'a>(
    response: &'a Value,
    page: usize,
    region: &Region,
    stack_count: usize,
    retained_bytes: usize,
) -> Result<(usize, usize, Option<&'a str>), CloudFormationIngestError> {
    let (object, summaries) = page_parts(response, page)?;
    let inner_stack_count = stack_count
        .checked_add(summaries.len())
        .filter(|count| *count <= MAX_CLOUDFORMATION_SNAPSHOT_STACKS)
        .ok_or(CloudFormationIngestError::TooManyStacks)?;
    let mut inner_retained_bytes =
        add_retained_bytes(retained_bytes, std::mem::size_of::<StackListPage>())?;
    let next_token = parse_next_token(object.get("NextToken"))
        .map_err(|source| CloudFormationIngestError::InvalidPage { page, source })?;
    if let Some(token) = next_token {
        inner_retained_bytes = add_retained_bytes(inner_retained_bytes, token.len())?;
    }
    for summary in summaries {
        let next_object = summary.as_object();
        let stack_id_bytes = next_object
            .and_then(|value| value.get("StackId"))
            .and_then(Value::as_str)
            .filter(|value| value.len() <= 1024)
            .map_or(0, str::len);
        let status_bytes = next_object
            .and_then(|value| value.get("StackStatus"))
            .and_then(Value::as_str)
            .filter(|value| value.len() <= 1024)
            .map_or(0, str::len);
        let record_bytes = std::mem::size_of::<StackRecord>()
            .checked_mul(2)
            .and_then(|bytes| bytes.checked_add(region.as_str().len()))
            .and_then(|bytes| bytes.checked_add(stack_id_bytes))
            .and_then(|bytes| bytes.checked_add(status_bytes))
            .ok_or(CloudFormationIngestError::RetainedDataLimitExceeded)?;
        inner_retained_bytes = add_retained_bytes(inner_retained_bytes, record_bytes)?;
    }
    Ok((inner_stack_count, inner_retained_bytes, next_token))
}

fn preflight_snapshot(
    evidence: &[SnapshotPageEvidence<'_>],
    region: &Region,
) -> Result<(), CloudFormationIngestError> {
    let page_storage = std::mem::size_of::<StackListPage>()
        .checked_mul(evidence.len())
        .ok_or(CloudFormationIngestError::RetainedDataLimitExceeded)?;
    let mut stack_count = 0usize;
    let mut retained_bytes = add_retained_bytes(
        page_storage,
        add_retained_bytes(
            std::mem::size_of::<CloudFormationSnapshotPageSet>(),
            region.as_str().len(),
        )?,
    )?;
    let mut tokens = std::collections::HashSet::new();
    for (page, item) in evidence.iter().enumerate() {
        let SnapshotPageEvidence::Succeeded { response, .. } = item else {
            continue;
        };
        let next_token;
        (stack_count, retained_bytes, next_token) =
            preflight_page(response, page, region, stack_count, retained_bytes)?;
        let Some(token) = next_token else { continue };
        if evidence.len() == 1 {
            continue;
        }
        if tokens.is_empty() {
            tokens
                .try_reserve(evidence.len())
                .map_err(|_| CloudFormationIngestError::RetainedDataLimitExceeded)?;
        }
        if !tokens.insert(token) {
            return Err(CloudFormationIngestError::RepeatedNextToken);
        }
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
fn order_error(violation: decision::PageOrderViolation) -> CloudFormationIngestError {
    match violation {
        decision::PageOrderViolation::AfterTerminal => CloudFormationIngestError::PageAfterTerminal,
        decision::PageOrderViolation::AfterFailure => CloudFormationIngestError::PageAfterFailure,
        decision::PageOrderViolation::RequestTokenMismatch => {
            CloudFormationIngestError::RequestTokenMismatch
        }
    }
}

impl CloudFormationSnapshotPageSet {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        (result is Ok) ==> decision::page_set_preserves_parsed_pages(result->Ok_0, evidence),
    ))]
    pub fn from_evidence(
        region: Region,
        evidence: Option<&[SnapshotPageEvidence<'_>]>,
    ) -> Result<Self, CloudFormationIngestError> {
        if !super::cloudformation_stack::valid_capture_region(&region) {
            return Err(CloudFormationIngestError::InvalidRegion);
        }
        let Some(present_evidence) = evidence else {
            return Ok(Self {
                region,
                pages: Box::new([]),
                evidence_count: 0,
                terminal_page: None,
                failed_page: None,
                coverage: ScopeOutcome::Unobserved,
            });
        };
        if present_evidence.is_empty() {
            return Err(CloudFormationIngestError::EmptyPageSet);
        }
        if !page_count_within_limit(present_evidence.len()) {
            return Err(CloudFormationIngestError::TooManyPages);
        }
        preflight_snapshot(present_evidence, &region)?;
        Self::parse_pages(region, present_evidence)
    }

    #[must_use]
    pub fn region(&self) -> &Region {
        &self.region
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == self.pages@,))]
    #[must_use]
    pub fn pages(&self) -> &[StackListPage] {
        &self.pages
    }

    pub fn stacks(&self) -> impl Iterator<Item = &StackRecord> + '_ {
        self.pages.iter().flat_map(StackListPage::records)
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.evidence_count,))]
    #[must_use]
    pub fn evidence_count(&self) -> usize {
        self.evidence_count
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.terminal_page,))]
    #[must_use]
    pub fn terminal_page(&self) -> Option<usize> {
        self.terminal_page
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.failed_page,))]
    #[must_use]
    pub fn failed_page(&self) -> Option<usize> {
        self.failed_page
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.coverage,))]
    #[must_use]
    pub fn coverage(&self) -> ScopeOutcome {
        self.coverage
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        (result is Ok) ==> decision::page_set_preserves_parsed_pages(result->Ok_0, Some(evidence)),
    ))]
    fn parse_pages(
        region: Region,
        evidence: &[SnapshotPageEvidence<'_>],
    ) -> Result<Self, CloudFormationIngestError> {
        let mut pages = Vec::new();
        pages
            .try_reserve_exact(evidence.len())
            .map_err(|_| CloudFormationIngestError::RetainedDataLimitExceeded)?;
        let mut terminal_page = None;
        let mut failed_page = None;

        #[cfg_attr(inventory_verus, verus_spec(
            invariant index as int <= evidence@.len(),
                decision::parsed_page_publication(evidence@, index as int, pages@, &region),
                decision::terminal_page_matches(evidence@, index as int, terminal_page),
                decision::failed_page_matches(evidence@, index as int, failed_page),
            decreases evidence@.len() - index as int,
        ))]
        for (index, item) in evidence.iter().enumerate() {
            #[cfg(inventory_verus)]
            proof! { assert(*item == evidence@[index as int]); }
            if let Some(violation) = decision::page_order_violation(
                terminal_page.is_some(),
                failed_page.is_some(),
                item.request_token() == pages.last().and_then(StackListPage::next_token),
                matches!(item, SnapshotPageEvidence::Failed { .. }),
                index.checked_add(1) == Some(evidence.len()),
            ) {
                return Err(order_error(violation));
            }
            let SnapshotPageEvidence::Succeeded {
                response, terminal, ..
            } = item
            else {
                failed_page = Some(index);
                continue;
            };
            let page = parse_stack_list_response(response, region.clone()).map_err(|source| {
                CloudFormationIngestError::InvalidPage {
                    page: index,
                    source,
                }
            })?;
            let parsed_terminal = page.next_token().is_none();
            let terminal_claim = *terminal == PageTerminalEvidence::Terminal;
            if !decision::terminal_evidence_matches(parsed_terminal, terminal_claim) {
                return Err(CloudFormationIngestError::TerminalEvidenceMismatch);
            }
            if parsed_terminal {
                terminal_page = Some(index);
            }
            pages.push(page);
        }

        let coverage = page_set_coverage(
            evidence.len(),
            terminal_page.is_some(),
            failed_page.is_some(),
        );
        Ok(Self {
            region,
            pages: pages.into_boxed_slice(),
            evidence_count: evidence.len(),
            terminal_page,
            failed_page,
            coverage,
        })
    }
}

#[cfg_attr(flux, flux::sig(fn(page_count: usize) -> bool[page_count <= 1024]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (page_count <= MAX_CLOUDFORMATION_SNAPSHOT_PAGES),
))]
fn page_count_within_limit(page_count: usize) -> bool {
    page_count <= MAX_CLOUDFORMATION_SNAPSHOT_PAGES
}
