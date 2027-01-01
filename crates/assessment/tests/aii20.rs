#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::iac::cloudformation_ingest::{
    CloudFormationIngestError, CloudFormationSnapshotPageSet, PageTerminalEvidence,
    SnapshotPageEvidence,
};
#[path = "aii20/publication.rs"]
mod publication;

#[path = "aii20/production_binding.rs"]
mod production_binding;

use inventory_assessment::iac::cloudformation_stack::{CapturedField, StackStatus};
use inventory_core::inventory::{Region, ScopeOutcome};
use serde_json::{Value, json};
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

const REGION_NAME: &str = "us-east-1";
const FIRST_STACK_ID: &str = "arn:aws:cloudformation:us-east-1:111122223333:stack/payments-api/9f4a2d10-8b31-4b65-a14d-732f1e6c0a12";
const SECOND_STACK_ID: &str = "arn:aws:cloudformation:us-east-1:111122223333:stack/payments-database/2c781b44-65ea-4e13-8a52-9d4bf6c16307";
const CURSOR_2: &str = "page-cursor-2";
const CURSOR_3: &str = "page-cursor-3";

fn region() -> Result<Region, Box<dyn Error>> {
    Ok(Region::parse(REGION_NAME)?)
}

fn page(stack_id: &str, stack_name: &str, status: &str, next_token: Option<&str>) -> Value {
    let mut response = json!({
        "StackSummaries": [{
            "StackId": stack_id,
            "StackName": stack_name,
            "CreationTime": "2025-03-14T09:26:53Z",
            "StackStatus": status,
            "StackStatusReason": "Captured from the CloudFormation ListStacks response"
        }]
    });
    if let Some(token) = next_token {
        response["NextToken"] = Value::String(token.to_owned());
    }
    response
}

#[derive(Debug, PartialEq, Eq)]
struct StackObservation {
    stack_id: String,
    region: String,
    status: StackStatus,
    stack_id_evidence: CapturedField,
    status_evidence: CapturedField,
}

#[derive(Debug, PartialEq, Eq)]
struct CaptureObservation {
    region: String,
    coverage: ScopeOutcome,
    evidence_count: usize,
    terminal_page: Option<usize>,
    failed_page: Option<usize>,
    page_tokens: Vec<Option<String>>,
    stacks: Vec<StackObservation>,
}

fn expected_capture(
    coverage: ScopeOutcome,
    evidence_count: usize,
    terminal_page: Option<usize>,
    failed_page: Option<usize>,
    page_tokens: &[Option<&str>],
    stacks: &[(&str, StackStatus)],
) -> CaptureObservation {
    CaptureObservation {
        region: REGION_NAME.to_owned(),
        coverage,
        evidence_count,
        terminal_page,
        failed_page,
        page_tokens: page_tokens
            .iter()
            .map(|token| token.map(str::to_owned))
            .collect(),
        stacks: stacks
            .iter()
            .map(|(stack_id, status)| StackObservation {
                stack_id: (*stack_id).to_owned(),
                region: REGION_NAME.to_owned(),
                status: status.clone(),
                stack_id_evidence: CapturedField::Present,
                status_evidence: CapturedField::Present,
            })
            .collect(),
    }
}

fn observe_capture(snapshot: &CloudFormationSnapshotPageSet) -> CaptureObservation {
    CaptureObservation {
        region: snapshot.region().as_str().to_owned(),
        coverage: snapshot.coverage(),
        evidence_count: snapshot.evidence_count(),
        terminal_page: snapshot.terminal_page(),
        failed_page: snapshot.failed_page(),
        page_tokens: snapshot
            .pages()
            .iter()
            .map(|page| page.next_token().map(str::to_owned))
            .collect(),
        stacks: snapshot
            .stacks()
            .map(|stack| StackObservation {
                stack_id: stack.stack_id().as_str().to_owned(),
                region: stack.region().as_str().to_owned(),
                status: stack.status().clone(),
                stack_id_evidence: stack.evidence().stack_id(),
                status_evidence: stack.evidence().status(),
            })
            .collect(),
    }
}

fn assert_capture(
    snapshot: &CloudFormationSnapshotPageSet,
    coverage: ScopeOutcome,
    evidence_count: usize,
    terminal_page: Option<usize>,
    failed_page: Option<usize>,
    page_tokens: &[Option<&str>],
    stacks: &[(&str, StackStatus)],
) {
    assert_eq!(
        observe_capture(snapshot),
        expected_capture(
            coverage,
            evidence_count,
            terminal_page,
            failed_page,
            page_tokens,
            stacks,
        ),
    );
}

#[test]
fn absent_capture_is_unobserved_but_an_explicitly_empty_capture_is_invalid() -> TestResult {
    let absent = CloudFormationSnapshotPageSet::from_evidence(region()?, None)?;
    assert_capture(&absent, ScopeOutcome::Unobserved, 0, None, None, &[], &[]);
    assert_eq!(
        CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&[])),
        Err(CloudFormationIngestError::EmptyPageSet),
    );
    Ok(())
}

#[test]
fn successful_multi_page_snapshot_has_complete_regional_coverage() -> TestResult {
    let first_response = page(
        FIRST_STACK_ID,
        "payments-api",
        "UPDATE_IN_PROGRESS",
        Some(CURSOR_2),
    );
    let second_response = page(
        SECOND_STACK_ID,
        "payments-database",
        "CREATE_COMPLETE",
        None,
    );
    let evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Succeeded {
            request_token: Some(CURSOR_2),
            response: &second_response,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];
    let snapshot = CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&evidence))?;
    assert_eq!(snapshot.region().as_str(), REGION_NAME);
    assert_capture(
        &snapshot,
        ScopeOutcome::Complete,
        2,
        Some(1),
        None,
        &[Some(CURSOR_2), None],
        &[
            (FIRST_STACK_ID, StackStatus::UpdateInProgress),
            (SECOND_STACK_ID, StackStatus::CreateComplete),
        ],
    );
    Ok(())
}

#[test]
fn duplicate_stack_records_across_pages_keep_multiplicity_and_order() -> TestResult {
    let first_response = page(
        FIRST_STACK_ID,
        "payments-api",
        "CREATE_COMPLETE",
        Some(CURSOR_2),
    );
    let second_response = page(FIRST_STACK_ID, "payments-api", "UPDATE_COMPLETE", None);
    let evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Succeeded {
            request_token: Some(CURSOR_2),
            response: &second_response,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];
    let snapshot = CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&evidence))?;
    assert_capture(
        &snapshot,
        ScopeOutcome::Complete,
        2,
        Some(1),
        None,
        &[Some(CURSOR_2), None],
        &[
            (FIRST_STACK_ID, StackStatus::CreateComplete),
            (FIRST_STACK_ID, StackStatus::UpdateComplete),
        ],
    );
    Ok(())
}

#[test]
fn rejected_capture_does_not_drop_byte_identical_stacks_from_a_later_capture() -> TestResult {
    let first_response = page(
        FIRST_STACK_ID,
        "payments-api",
        "CREATE_COMPLETE",
        Some(CURSOR_2),
    );
    let second_response = page(FIRST_STACK_ID, "payments-api", "CREATE_COMPLETE", None);
    assert_eq!(
        serde_json::to_vec(&first_response["StackSummaries"][0])?,
        serde_json::to_vec(&second_response["StackSummaries"][0])?,
    );
    let rejected_evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Succeeded {
            request_token: Some("wrong-cursor"),
            response: &second_response,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];
    assert_eq!(
        CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&rejected_evidence)),
        Err(CloudFormationIngestError::RequestTokenMismatch),
    );
    let recovered_evidence = [
        rejected_evidence[0],
        SnapshotPageEvidence::Succeeded {
            request_token: Some(CURSOR_2),
            response: &second_response,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];
    let recovered =
        CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&recovered_evidence))?;
    assert_capture(
        &recovered,
        ScopeOutcome::Complete,
        2,
        Some(1),
        None,
        &[Some(CURSOR_2), None],
        &[
            (FIRST_STACK_ID, StackStatus::CreateComplete),
            (FIRST_STACK_ID, StackStatus::CreateComplete),
        ],
    );
    let changed_response = page(FIRST_STACK_ID, "payments-api", "UPDATE_COMPLETE", None);
    let rejected_changed_status = [
        rejected_evidence[0],
        SnapshotPageEvidence::Succeeded {
            request_token: Some("wrong-cursor"),
            response: &changed_response,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];
    assert_eq!(
        CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&rejected_changed_status)),
        Err(CloudFormationIngestError::RequestTokenMismatch),
    );
    let recovered_changed_status = [
        rejected_changed_status[0],
        SnapshotPageEvidence::Succeeded {
            request_token: Some(CURSOR_2),
            response: &changed_response,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];
    let inner_recovered_changed_status =
        CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&recovered_changed_status))?;
    assert_capture(
        &inner_recovered_changed_status,
        ScopeOutcome::Complete,
        2,
        Some(1),
        None,
        &[Some(CURSOR_2), None],
        &[
            (FIRST_STACK_ID, StackStatus::CreateComplete),
            (FIRST_STACK_ID, StackStatus::UpdateComplete),
        ],
    );
    Ok(())
}

#[test]
fn failed_followup_keeps_the_successful_page_and_its_cursor_without_complete_coverage() -> TestResult
{
    let earlier_response = page(FIRST_STACK_ID, "payments-api", "CREATE_COMPLETE", None);
    let earlier_evidence = [SnapshotPageEvidence::Succeeded {
        request_token: None,
        response: &earlier_response,
        terminal: PageTerminalEvidence::Terminal,
    }];
    let earlier = CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&earlier_evidence))?;
    assert_capture(
        &earlier,
        ScopeOutcome::Complete,
        1,
        Some(0),
        None,
        &[None],
        &[(FIRST_STACK_ID, StackStatus::CreateComplete)],
    );

    let first_response = page(
        FIRST_STACK_ID,
        "payments-api",
        "UPDATE_IN_PROGRESS",
        Some(CURSOR_2),
    );
    let evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Failed {
            request_token: Some(CURSOR_2),
        },
    ];
    let failed = CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&evidence))?;
    assert_capture(
        &failed,
        ScopeOutcome::Failed,
        2,
        None,
        Some(1),
        &[Some(CURSOR_2)],
        &[(FIRST_STACK_ID, StackStatus::UpdateInProgress)],
    );
    assert_eq!(
        observe_capture(&earlier),
        expected_capture(
            ScopeOutcome::Complete,
            1,
            Some(0),
            None,
            &[None],
            &[(FIRST_STACK_ID, StackStatus::CreateComplete)],
        ),
    );
    Ok(())
}

#[test]
fn successful_followup_rejects_a_mismatched_request_cursor() -> TestResult {
    let first_response = page(
        FIRST_STACK_ID,
        "payments-api",
        "UPDATE_IN_PROGRESS",
        Some(CURSOR_2),
    );
    let second_response = page(
        SECOND_STACK_ID,
        "payments-database",
        "CREATE_COMPLETE",
        None,
    );
    let evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Succeeded {
            request_token: Some("wrong-cursor"),
            response: &second_response,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];
    assert_eq!(
        CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&evidence)),
        Err(CloudFormationIngestError::RequestTokenMismatch),
    );
    Ok(())
}

#[derive(Clone, Copy)]
enum ModelPage {
    Succeeded {
        request_token: Option<&'static str>,
        stack_id: &'static str,
        stack_name: &'static str,
        status: &'static str,
        next_token: Option<&'static str>,
        terminal: PageTerminalEvidence,
    },
    Failed {
        request_token: Option<&'static str>,
    },
}

enum ModelEvidence {
    Absent,
    Pages(Vec<ModelPage>),
}

fn model_page(
    stack_id: &'static str,
    stack_name: &'static str,
    status: &'static str,
    request_token: Option<&'static str>,
    next_token: Option<&'static str>,
    terminal: PageTerminalEvidence,
) -> ModelPage {
    ModelPage::Succeeded {
        request_token,
        stack_id,
        stack_name,
        status,
        next_token,
        terminal,
    }
}

fn model_failure(request_token: Option<&'static str>) -> ModelPage {
    ModelPage::Failed { request_token }
}

fn run_model_capture(
    modeled: ModelEvidence,
) -> Result<CaptureObservation, CloudFormationIngestError> {
    let region =
        Region::parse(REGION_NAME).map_err(|_| CloudFormationIngestError::InvalidRegion)?;
    let Some(pages) = (match modeled {
        ModelEvidence::Absent => {
            return CloudFormationSnapshotPageSet::from_evidence(region, None)
                .map(|snapshot| observe_capture(&snapshot));
        }
        ModelEvidence::Pages(pages) => Some(pages),
    }) else {
        return Err(CloudFormationIngestError::EmptyPageSet);
    };
    let responses = pages
        .iter()
        .map(|item_modeled| match item_modeled {
            ModelPage::Succeeded {
                stack_id,
                stack_name,
                status,
                next_token,
                ..
            } => page(stack_id, stack_name, status, *next_token),
            ModelPage::Failed { .. } => json!({"StackSummaries": []}),
        })
        .collect::<Vec<_>>();
    let evidence = pages
        .iter()
        .zip(&responses)
        .map(|(item_modeled, response)| match item_modeled {
            ModelPage::Succeeded {
                request_token,
                terminal,
                ..
            } => SnapshotPageEvidence::Succeeded {
                request_token: *request_token,
                response,
                terminal: *terminal,
            },
            ModelPage::Failed { request_token } => SnapshotPageEvidence::Failed {
                request_token: *request_token,
            },
        })
        .collect::<Vec<_>>();
    CloudFormationSnapshotPageSet::from_evidence(region, Some(&evidence))
        .map(|snapshot| observe_capture(&snapshot))
}

fn assert_model_transition(
    scenario: &str,
    input: ModelEvidence,
    expected: Result<CaptureObservation, CloudFormationIngestError>,
) {
    assert_eq!(
        run_model_capture(input),
        expected,
        "model scenario {scenario}"
    );
}

#[test]
fn finite_model_scenarios_match_real_parser_and_consumer_transitions() -> TestResult {
    let scenarios = [
        (
            "edge",
            ModelEvidence::Absent,
            Ok(expected_capture(
                ScopeOutcome::Unobserved,
                0,
                None,
                None,
                &[],
                &[],
            )),
        ),
        (
            "empty-page-set",
            ModelEvidence::Pages(vec![]),
            Err(CloudFormationIngestError::EmptyPageSet),
        ),
        (
            "happy",
            ModelEvidence::Pages(vec![
                model_page(
                    FIRST_STACK_ID,
                    "payments-api",
                    "CREATE_COMPLETE",
                    None,
                    Some(CURSOR_2),
                    PageTerminalEvidence::MorePages,
                ),
                model_page(
                    SECOND_STACK_ID,
                    "payments-database",
                    "CREATE_COMPLETE",
                    Some(CURSOR_2),
                    None,
                    PageTerminalEvidence::Terminal,
                ),
            ]),
            Ok(expected_capture(
                ScopeOutcome::Complete,
                2,
                Some(1),
                None,
                &[Some(CURSOR_2), None],
                &[
                    (FIRST_STACK_ID, StackStatus::CreateComplete),
                    (SECOND_STACK_ID, StackStatus::CreateComplete),
                ],
            )),
        ),
        (
            "partial",
            ModelEvidence::Pages(vec![model_page(
                FIRST_STACK_ID,
                "payments-api",
                "CREATE_COMPLETE",
                None,
                Some(CURSOR_2),
                PageTerminalEvidence::MorePages,
            )]),
            Ok(expected_capture(
                ScopeOutcome::Partial,
                1,
                None,
                None,
                &[Some(CURSOR_2)],
                &[(FIRST_STACK_ID, StackStatus::CreateComplete)],
            )),
        ),
        (
            "token-mismatch",
            ModelEvidence::Pages(vec![
                model_page(
                    FIRST_STACK_ID,
                    "payments-api",
                    "CREATE_COMPLETE",
                    None,
                    Some(CURSOR_2),
                    PageTerminalEvidence::MorePages,
                ),
                model_page(
                    SECOND_STACK_ID,
                    "payments-database",
                    "CREATE_COMPLETE",
                    Some("wrong-cursor"),
                    None,
                    PageTerminalEvidence::Terminal,
                ),
            ]),
            Err(CloudFormationIngestError::RequestTokenMismatch),
        ),
        (
            "third-page-token-mismatch",
            ModelEvidence::Pages(vec![
                model_page(
                    FIRST_STACK_ID,
                    "payments-api",
                    "CREATE_COMPLETE",
                    None,
                    Some(CURSOR_2),
                    PageTerminalEvidence::MorePages,
                ),
                model_page(
                    SECOND_STACK_ID,
                    "payments-database",
                    "CREATE_COMPLETE",
                    Some(CURSOR_2),
                    Some(CURSOR_3),
                    PageTerminalEvidence::MorePages,
                ),
                model_page(
                    FIRST_STACK_ID,
                    "payments-api",
                    "UPDATE_COMPLETE",
                    Some("wrong-cursor"),
                    None,
                    PageTerminalEvidence::Terminal,
                ),
            ]),
            Err(CloudFormationIngestError::RequestTokenMismatch),
        ),
        (
            "payload-variation",
            ModelEvidence::Pages(vec![
                model_page(
                    FIRST_STACK_ID,
                    "payments-api",
                    "UPDATE_COMPLETE",
                    None,
                    Some(CURSOR_2),
                    PageTerminalEvidence::MorePages,
                ),
                model_page(
                    SECOND_STACK_ID,
                    "payments-database",
                    "CREATE_COMPLETE",
                    Some(CURSOR_2),
                    None,
                    PageTerminalEvidence::Terminal,
                ),
            ]),
            Ok(expected_capture(
                ScopeOutcome::Complete,
                2,
                Some(1),
                None,
                &[Some(CURSOR_2), None],
                &[
                    (FIRST_STACK_ID, StackStatus::UpdateComplete),
                    (SECOND_STACK_ID, StackStatus::CreateComplete),
                ],
            )),
        ),
        (
            "first-page-failure",
            ModelEvidence::Pages(vec![model_failure(None)]),
            Ok(expected_capture(
                ScopeOutcome::Failed,
                1,
                None,
                Some(0),
                &[],
                &[],
            )),
        ),
        (
            "third-page-failure",
            ModelEvidence::Pages(vec![
                model_page(
                    FIRST_STACK_ID,
                    "payments-api",
                    "CREATE_COMPLETE",
                    None,
                    Some(CURSOR_2),
                    PageTerminalEvidence::MorePages,
                ),
                model_page(
                    SECOND_STACK_ID,
                    "payments-database",
                    "CREATE_COMPLETE",
                    Some(CURSOR_2),
                    Some(CURSOR_3),
                    PageTerminalEvidence::MorePages,
                ),
                model_failure(Some(CURSOR_3)),
            ]),
            Ok(expected_capture(
                ScopeOutcome::Failed,
                3,
                None,
                Some(2),
                &[Some(CURSOR_2), Some(CURSOR_3)],
                &[
                    (FIRST_STACK_ID, StackStatus::CreateComplete),
                    (SECOND_STACK_ID, StackStatus::CreateComplete),
                ],
            )),
        ),
        (
            "duplicate-pages",
            ModelEvidence::Pages(vec![
                model_page(
                    FIRST_STACK_ID,
                    "payments-api",
                    "CREATE_COMPLETE",
                    None,
                    Some(CURSOR_2),
                    PageTerminalEvidence::MorePages,
                ),
                model_page(
                    FIRST_STACK_ID,
                    "payments-api",
                    "UPDATE_COMPLETE",
                    Some(CURSOR_2),
                    None,
                    PageTerminalEvidence::Terminal,
                ),
            ]),
            Ok(expected_capture(
                ScopeOutcome::Complete,
                2,
                Some(1),
                None,
                &[Some(CURSOR_2), None],
                &[
                    (FIRST_STACK_ID, StackStatus::CreateComplete),
                    (FIRST_STACK_ID, StackStatus::UpdateComplete),
                ],
            )),
        ),
        (
            "duplicate-identical-pages",
            ModelEvidence::Pages(vec![
                model_page(
                    FIRST_STACK_ID,
                    "payments-api",
                    "CREATE_COMPLETE",
                    None,
                    Some(CURSOR_2),
                    PageTerminalEvidence::MorePages,
                ),
                model_page(
                    FIRST_STACK_ID,
                    "payments-api",
                    "CREATE_COMPLETE",
                    Some(CURSOR_2),
                    None,
                    PageTerminalEvidence::Terminal,
                ),
            ]),
            Ok(expected_capture(
                ScopeOutcome::Complete,
                2,
                Some(1),
                None,
                &[Some(CURSOR_2), None],
                &[
                    (FIRST_STACK_ID, StackStatus::CreateComplete),
                    (FIRST_STACK_ID, StackStatus::CreateComplete),
                ],
            )),
        ),
    ];
    for (scenario, input, expected) in scenarios {
        assert_model_transition(scenario, input, expected);
    }

    let first = page(
        FIRST_STACK_ID,
        "payments-api",
        "CREATE_COMPLETE",
        Some(CURSOR_2),
    );
    let identical = page(FIRST_STACK_ID, "payments-api", "CREATE_COMPLETE", None);
    assert_eq!(
        serde_json::to_vec(&first["StackSummaries"][0])?,
        serde_json::to_vec(&identical["StackSummaries"][0])?,
    );
    assert_model_transition(
        "rejected-identical-duplicate-recovery: rejected attempt",
        ModelEvidence::Pages(vec![
            model_page(
                FIRST_STACK_ID,
                "payments-api",
                "CREATE_COMPLETE",
                None,
                Some(CURSOR_2),
                PageTerminalEvidence::MorePages,
            ),
            model_page(
                FIRST_STACK_ID,
                "payments-api",
                "CREATE_COMPLETE",
                Some("wrong-cursor"),
                None,
                PageTerminalEvidence::Terminal,
            ),
        ]),
        Err(CloudFormationIngestError::RequestTokenMismatch),
    );
    assert_model_transition(
        "rejected-identical-duplicate-recovery: fresh capture",
        ModelEvidence::Pages(vec![
            model_page(
                FIRST_STACK_ID,
                "payments-api",
                "CREATE_COMPLETE",
                None,
                Some(CURSOR_2),
                PageTerminalEvidence::MorePages,
            ),
            model_page(
                FIRST_STACK_ID,
                "payments-api",
                "CREATE_COMPLETE",
                Some(CURSOR_2),
                None,
                PageTerminalEvidence::Terminal,
            ),
        ]),
        Ok(expected_capture(
            ScopeOutcome::Complete,
            2,
            Some(1),
            None,
            &[Some(CURSOR_2), None],
            &[
                (FIRST_STACK_ID, StackStatus::CreateComplete),
                (FIRST_STACK_ID, StackStatus::CreateComplete),
            ],
        )),
    );
    assert_model_transition(
        "rejected-duplicate-recovery: fresh capture with changed status",
        ModelEvidence::Pages(vec![
            model_page(
                FIRST_STACK_ID,
                "payments-api",
                "CREATE_COMPLETE",
                None,
                Some(CURSOR_2),
                PageTerminalEvidence::MorePages,
            ),
            model_page(
                FIRST_STACK_ID,
                "payments-api",
                "UPDATE_COMPLETE",
                Some(CURSOR_2),
                None,
                PageTerminalEvidence::Terminal,
            ),
        ]),
        Ok(expected_capture(
            ScopeOutcome::Complete,
            2,
            Some(1),
            None,
            &[Some(CURSOR_2), None],
            &[
                (FIRST_STACK_ID, StackStatus::CreateComplete),
                (FIRST_STACK_ID, StackStatus::UpdateComplete),
            ],
        )),
    );
    Ok(())
}

#[test]
fn failure_model_replay_and_recovery_match_public_capture_transitions() -> TestResult {
    let first = page(
        FIRST_STACK_ID,
        "payments-api",
        "CREATE_COMPLETE",
        Some(CURSOR_2),
    );
    let terminal = page(
        SECOND_STACK_ID,
        "payments-database",
        "CREATE_COMPLETE",
        None,
    );
    let successful = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: &first,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Succeeded {
            request_token: Some(CURSOR_2),
            response: &terminal,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];
    let initial = CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&successful))?;
    assert_capture(
        &initial,
        ScopeOutcome::Complete,
        2,
        Some(1),
        None,
        &[Some(CURSOR_2), None],
        &[
            (FIRST_STACK_ID, StackStatus::CreateComplete),
            (SECOND_STACK_ID, StackStatus::CreateComplete),
        ],
    );
    let failed_evidence = [
        successful[0],
        SnapshotPageEvidence::Failed {
            request_token: Some(CURSOR_2),
        },
    ];
    let failed = CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&failed_evidence))?;
    assert_capture(
        &failed,
        ScopeOutcome::Failed,
        2,
        None,
        Some(1),
        &[Some(CURSOR_2)],
        &[(FIRST_STACK_ID, StackStatus::CreateComplete)],
    );
    let recovered = CloudFormationSnapshotPageSet::from_evidence(region()?, Some(&successful))?;
    assert_capture(
        &recovered,
        ScopeOutcome::Complete,
        2,
        Some(1),
        None,
        &[Some(CURSOR_2), None],
        &[
            (FIRST_STACK_ID, StackStatus::CreateComplete),
            (SECOND_STACK_ID, StackStatus::CreateComplete),
        ],
    );
    Ok(())
}
