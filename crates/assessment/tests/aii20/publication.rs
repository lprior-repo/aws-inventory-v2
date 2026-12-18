use super::{CURSOR_2, FIRST_STACK_ID, SECOND_STACK_ID, StackStatus, TestResult, page, region};
use inventory_assessment::iac::cloudformation_coverage::{
    CoverageState, SnapshotStackListPublication,
};
use inventory_assessment::iac::cloudformation_ingest::{
    CloudFormationIngestError, PageTerminalEvidence, SnapshotPageEvidence,
};
use proptest::prelude::*;
use serde_json::{Value, json};
use std::error::Error;

#[test]
fn snapshot_publication_replaces_rejected_and_recovers_duplicate_records() -> TestResult {
    let first_response = page(
        FIRST_STACK_ID,
        "payments-api",
        "CREATE_COMPLETE",
        Some(CURSOR_2),
    );
    let identical_response = page(FIRST_STACK_ID, "payments-api", "CREATE_COMPLETE", None);
    let identical_first = first_response
        .get("StackSummaries")
        .and_then(Value::as_array)
        .and_then(|records| records.first())
        .ok_or("missing first stack record")?;
    let identical_second = identical_response
        .get("StackSummaries")
        .and_then(Value::as_array)
        .and_then(|records| records.first())
        .ok_or("missing second stack record")?;
    assert_eq!(
        serde_json::to_vec(identical_first)?,
        serde_json::to_vec(identical_second)?,
    );
    let changed_response = page(FIRST_STACK_ID, "payments-api", "UPDATE_COMPLETE", None);
    let mut publication = SnapshotStackListPublication::new(region()?);
    assert_rejection_replaces_previous(&mut publication, &first_response, &identical_response)?;
    assert_duplicate_recovery(
        &mut publication,
        &first_response,
        &identical_response,
        StackStatus::CreateComplete,
    )?;
    assert_rejection_replaces_previous(&mut publication, &first_response, &changed_response)?;
    assert_duplicate_recovery(
        &mut publication,
        &first_response,
        &changed_response,
        StackStatus::UpdateComplete,
    )?;
    assert_failed_and_absent_replacements(&mut publication, &first_response)?;
    Ok(())
}

fn assert_rejection_replaces_previous(
    publication: &mut SnapshotStackListPublication,
    first_response: &Value,
    second_response: &Value,
) -> TestResult {
    let initial_response = page(
        SECOND_STACK_ID,
        "payments-database",
        "CREATE_COMPLETE",
        None,
    );
    let initial = [SnapshotPageEvidence::Succeeded {
        request_token: None,
        response: &initial_response,
        terminal: PageTerminalEvidence::Terminal,
    }];
    replace(publication, Some(&initial))?;
    assert_eq!(publication.coverage().state(), CoverageState::Complete);
    let prior_records = publication.records().collect::<Vec<_>>();
    assert_eq!(prior_records.len(), 1);
    let prior_record = prior_records
        .first()
        .ok_or("missing prior published record")?;
    assert_eq!(prior_record.stack_id().as_str(), SECOND_STACK_ID);
    let rejected = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Succeeded {
            request_token: Some("wrong-cursor"),
            response: second_response,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];
    replace(publication, Some(&rejected))?;
    assert_eq!(
        publication.failure(),
        Some(&CloudFormationIngestError::RequestTokenMismatch),
    );
    assert!(publication.snapshot().is_none());
    assert_eq!(publication.records().count(), 0);
    assert_eq!(publication.coverage().state(), CoverageState::Failed);
    Ok(())
}

fn assert_duplicate_recovery(
    publication: &mut SnapshotStackListPublication,
    first_response: &Value,
    second_response: &Value,
    second_status: StackStatus,
) -> TestResult {
    let evidence = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Succeeded {
            request_token: Some(CURSOR_2),
            response: second_response,
            terminal: PageTerminalEvidence::Terminal,
        },
    ];
    replace(publication, Some(&evidence))?;
    assert!(publication.failure().is_none());
    assert_eq!(publication.coverage().state(), CoverageState::Complete);
    let snapshot = publication.snapshot().ok_or("missing recovered snapshot")?;
    assert_eq!(snapshot.evidence_count(), 2);
    assert_eq!(snapshot.terminal_page(), Some(1));
    assert_eq!(snapshot.failed_page(), None);
    assert_eq!(
        snapshot
            .pages()
            .iter()
            .map(|page| page.next_token())
            .collect::<Vec<_>>(),
        [Some(CURSOR_2), None],
    );
    let records = publication.records().collect::<Vec<_>>();
    assert_eq!(records.len(), 2);
    let first = records.first().ok_or("missing first recovered record")?;
    let second = records.get(1).ok_or("missing second recovered record")?;
    assert_eq!(first.stack_id().as_str(), FIRST_STACK_ID);
    assert_eq!(first.status(), &StackStatus::CreateComplete);
    assert_eq!(second.stack_id().as_str(), FIRST_STACK_ID);
    assert_eq!(second.status(), &second_status);
    if second_status == StackStatus::CreateComplete {
        assert_eq!(
            serde_json::to_vec(stack_summary(first_response)?)?,
            serde_json::to_vec(stack_summary(second_response)?)?,
        );
        assert_eq!(first, second);
    }
    Ok(())
}

fn stack_summary(response: &Value) -> Result<&Value, Box<dyn Error>> {
    let summary = response
        .get("StackSummaries")
        .and_then(Value::as_array)
        .and_then(|summaries| summaries.first())
        .ok_or("missing stack summary")?;
    Ok(summary)
}

fn assert_failed_and_absent_replacements(
    publication: &mut SnapshotStackListPublication,
    first_response: &Value,
) -> TestResult {
    let failed = [
        SnapshotPageEvidence::Succeeded {
            request_token: None,
            response: first_response,
            terminal: PageTerminalEvidence::MorePages,
        },
        SnapshotPageEvidence::Failed {
            request_token: Some(CURSOR_2),
        },
    ];
    replace(publication, Some(&failed))?;
    assert!(publication.failure().is_none());
    assert_eq!(publication.coverage().state(), CoverageState::Failed);
    let failed_snapshot = publication
        .snapshot()
        .ok_or("missing failed-evidence snapshot")?;
    assert_eq!(failed_snapshot.evidence_count(), 2);
    assert_eq!(failed_snapshot.failed_page(), Some(1));
    assert_eq!(failed_snapshot.terminal_page(), None);
    assert_eq!(
        failed_snapshot
            .pages()
            .iter()
            .map(|page| page.next_token())
            .collect::<Vec<_>>(),
        [Some(CURSOR_2)],
    );
    let retained = publication.records().collect::<Vec<_>>();
    assert_eq!(retained.len(), 1);
    assert_eq!(
        retained
            .first()
            .ok_or("missing retained stack")?
            .stack_id()
            .as_str(),
        FIRST_STACK_ID,
    );
    replace(publication, None)?;
    assert_eq!(publication.coverage().state(), CoverageState::Unobserved);
    assert_eq!(publication.records().count(), 0);
    Ok(())
}

fn replace(
    publication: &mut SnapshotStackListPublication,
    evidence: Option<&[SnapshotPageEvidence<'_>]>,
) -> Result<(), Box<dyn Error>> {
    publication.replace_evidence(evidence);
    Ok(())
}

fn generated_page(statuses: &[bool], next_token: Option<&str>) -> Value {
    let summaries = statuses
        .iter()
        .map(|complete| {
            json!({
                "StackId": FIRST_STACK_ID,
                "StackName": "payments-api",
                "CreationTime": "2025-03-14T09:26:53Z",
                "StackStatus": if *complete { "CREATE_COMPLETE" } else { "UPDATE_COMPLETE" },
                "StackStatusReason": "Captured duplicate stack observation",
            })
        })
        .collect::<Vec<_>>();
    let mut response = json!({"StackSummaries": summaries});
    if let Some(token) = next_token {
        response["NextToken"] = json!(token);
    }
    response
}

fn expected_records(first: &[bool], second: &[bool]) -> Vec<(String, StackStatus)> {
    first
        .iter()
        .chain(second)
        .map(|complete| {
            (
                FIRST_STACK_ID.to_owned(),
                if *complete {
                    StackStatus::CreateComplete
                } else {
                    StackStatus::UpdateComplete
                },
            )
        })
        .collect()
}

fn published_records(publication: &SnapshotStackListPublication) -> Vec<(String, StackStatus)> {
    publication
        .records()
        .map(|record| {
            (
                record.stack_id().as_str().to_owned(),
                record.status().clone(),
            )
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(22020),
        ..ProptestConfig::default()
    })]

    #[test]
    fn snapshot_publication_preserves_generated_duplicate_order_across_rejection_and_recovery(
        first_statuses in prop::collection::vec(any::<bool>(), 1..5),
        second_statuses in prop::collection::vec(any::<bool>(), 1..5),
    ) {
        let region = region().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let first_page = generated_page(&first_statuses, Some(CURSOR_2));
        let second_page = generated_page(&second_statuses, None);
        let accepted = [
            SnapshotPageEvidence::Succeeded { request_token: None, response: &first_page, terminal: PageTerminalEvidence::MorePages },
            SnapshotPageEvidence::Succeeded { request_token: Some(CURSOR_2), response: &second_page, terminal: PageTerminalEvidence::Terminal },
        ];
        let expected = expected_records(&first_statuses, &second_statuses);
        let mut publication = SnapshotStackListPublication::new(region);
        publication.replace_evidence(Some(&accepted));
        prop_assert_eq!(publication.coverage().state(), CoverageState::Complete);
        prop_assert_eq!(&published_records(&publication), &expected);
        publication.replace_evidence(None);
        prop_assert_eq!(publication.coverage().state(), CoverageState::Unobserved);
        prop_assert!(published_records(&publication).is_empty());

        let rejected = [
            accepted[0],
            SnapshotPageEvidence::Succeeded { request_token: Some("mismatched-cursor"), response: &second_page, terminal: PageTerminalEvidence::Terminal },
        ];
        publication.replace_evidence(Some(&rejected));
        prop_assert_eq!(publication.failure(), Some(&CloudFormationIngestError::RequestTokenMismatch));
        prop_assert_eq!(publication.coverage().state(), CoverageState::Failed);
        prop_assert!(published_records(&publication).is_empty());

        publication.replace_evidence(Some(&accepted));
        prop_assert_eq!(publication.coverage().state(), CoverageState::Complete);
        prop_assert_eq!(&published_records(&publication), &expected);
        prop_assert!(publication.failure().is_none());
        publication.replace_evidence(None);
        prop_assert_eq!(publication.coverage().state(), CoverageState::Unobserved);
        prop_assert!(published_records(&publication).is_empty());
        publication.replace_evidence(Some(&accepted));
        prop_assert_eq!(publication.coverage().state(), CoverageState::Complete);
        prop_assert_eq!(&published_records(&publication), &expected);

        let failed_followup = [
            accepted[0],
            SnapshotPageEvidence::Failed { request_token: Some(CURSOR_2) },
        ];
        publication.replace_evidence(Some(&failed_followup));
        prop_assert!(publication.failure().is_none());
        prop_assert_eq!(publication.coverage().state(), CoverageState::Failed);
        prop_assert_eq!(
            published_records(&publication),
            expected_records(&first_statuses, &[]),
        );

        publication.replace_evidence(None);
        prop_assert_eq!(publication.coverage().state(), CoverageState::Unobserved);
        prop_assert!(published_records(&publication).is_empty());
    }
}

#[test]
fn rejected_publication_replacement_clears_the_previous_snapshot() -> TestResult {
    let valid_response = page(
        SECOND_STACK_ID,
        "payments-database",
        "CREATE_COMPLETE",
        None,
    );
    let valid = [SnapshotPageEvidence::Succeeded {
        request_token: None,
        response: &valid_response,
        terminal: PageTerminalEvidence::Terminal,
    }];
    let mut publication = SnapshotStackListPublication::new(region()?);
    replace(&mut publication, Some(&valid))?;
    assert!(publication.snapshot().is_some());
    let empty: [SnapshotPageEvidence<'_>; 0] = [];
    replace(&mut publication, Some(&empty))?;
    assert_eq!(
        publication.failure(),
        Some(&CloudFormationIngestError::EmptyPageSet),
    );
    assert!(publication.snapshot().is_none());
    assert_eq!(publication.records().count(), 0);
    assert_eq!(publication.coverage().state(), CoverageState::Failed);
    Ok(())
}
