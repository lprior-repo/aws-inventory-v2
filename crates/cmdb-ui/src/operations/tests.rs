use super::*;
use cmdb_ui::freshness::FreshnessRow;

fn row(outcome: &'static str) -> FreshnessRow {
    FreshnessRow {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        service: "ec2".to_owned(),
        operation: "DescribeVpcs".to_owned(),
        sweep_id: "sweep-1".to_owned(),
        has_parent: false,
        scope: "111111111111/us-east-1 ec2:DescribeVpcs".to_owned(),
        outcome,
        age: "1m".to_owned(),
        last_complete: "never".to_owned(),
    }
}

fn report(view: QueueView, rows: usize, matching: u64, total: u64) -> OperationsReport {
    OperationsReport {
        freshness: FreshnessPanel {
            summary: String::new(),
            total_scopes: total,
            matching_scopes: matching,
            counts: ScopeOutcomeCounts::default(),
            rows: vec![row("inaccessible"); rows],
            truncated: matching > u64::try_from(rows).unwrap_or(u64::MAX),
        },
        counts: DatabaseCounts::default(),
        lod: LodSummary::default(),
        view,
    }
}

fn view(filter: OutcomeFilter, search: &str) -> QueueView {
    QueueView {
        filter,
        search: search.to_owned(),
    }
}

#[test]
fn every_filter_maps_to_the_stored_outcome_it_names() {
    assert_eq!(OutcomeFilter::All.selection(), ScopeOutcomeSelection::All);
    assert_eq!(
        OutcomeFilter::FailedOrPartial.selection(),
        ScopeOutcomeSelection::FailedOrPartial
    );
    for (filter, outcome) in [
        (OutcomeFilter::Complete, ScopeOutcome::Complete),
        (OutcomeFilter::Partial, ScopeOutcome::Partial),
        (OutcomeFilter::Inaccessible, ScopeOutcome::Inaccessible),
        (OutcomeFilter::Unsupported, ScopeOutcome::Unsupported),
        (OutcomeFilter::Failed, ScopeOutcome::Failed),
        (OutcomeFilter::Unobserved, ScopeOutcome::Unobserved),
    ] {
        assert_eq!(filter.selection(), ScopeOutcomeSelection::Only(outcome));
        assert_eq!(filter.qualifier(), outcome.as_str());
    }
}

#[test]
fn outcome_breakdown_covers_each_stored_outcome() {
    let counts = ScopeOutcomeCounts {
        complete: 1,
        partial: 2,
        inaccessible: 3,
        unsupported: 4,
        failed: 5,
        unobserved: 6,
    };
    assert_eq!(outcome_count(counts, OutcomeFilter::Complete), 1);
    assert_eq!(outcome_count(counts, OutcomeFilter::Partial), 2);
    assert_eq!(outcome_count(counts, OutcomeFilter::Inaccessible), 3);
    assert_eq!(outcome_count(counts, OutcomeFilter::Unsupported), 4);
    assert_eq!(outcome_count(counts, OutcomeFilter::Failed), 5);
    assert_eq!(outcome_count(counts, OutcomeFilter::Unobserved), 6);
    assert_eq!(outcome_count(counts, OutcomeFilter::All), 0);
}

#[test]
fn capped_queue_reports_shown_of_matching_for_the_loaded_outcome() {
    let capped = report(view(OutcomeFilter::FailedOrPartial, ""), 250, 350, 26902);
    assert_eq!(
        queue_status(&capped),
        "Showing the oldest 250 of 350 failed or partial checks"
    );
    let everything = report(view(OutcomeFilter::All, ""), 250, 26902, 26902);
    assert_eq!(
        queue_status(&everything),
        "Showing the oldest 250 of 26,902 checks"
    );
    let complete = report(view(OutcomeFilter::Failed, ""), 32, 32, 26902);
    assert_eq!(queue_status(&complete), "32 failed checks · oldest first");
}

#[test]
fn empty_search_names_the_loaded_outcome_and_needle() {
    let empty = report(view(OutcomeFilter::Failed, "zzz"), 0, 0, 26902);
    assert_eq!(
        empty_queue(&empty),
        "No failed checks matching “zzz” · clear the search or pick another outcome"
    );
    assert_eq!(
        queue_status(&empty),
        "0 failed checks matching “zzz” · oldest first"
    );
    let none = report(view(OutcomeFilter::FailedOrPartial, ""), 0, 0, 3);
    assert_eq!(
        empty_queue(&none),
        "No failed or partial checks in saved inventory"
    );
    let unswept = report(view(OutcomeFilter::All, ""), 0, 0, 0);
    assert_eq!(empty_queue(&unswept), "No API check results saved");
}

#[test]
fn worker_queue_distinguishes_full_from_disconnect() -> Result<(), &'static str> {
    let (commands, queued) = mpsc::sync_channel(1);
    let worker = OperationsWorker {
        commands,
        results: None,
        thread: None,
    };
    let old = view(OutcomeFilter::All, "old");
    let new = view(OutcomeFilter::Failed, "new");
    worker
        .refresh("A".to_owned(), 1, old)
        .map_err(|_| "first refresh rejected")?;
    assert!(matches!(
        worker.refresh("B".to_owned(), 2, new.clone()),
        Err(TrySendError::Full(Command::Refresh { request: 2, .. }))
    ));
    let command = queued.try_recv().map_err(|_| "first refresh lost")?;
    assert!(matches!(command, Command::Refresh { request: 1, .. }));
    worker
        .refresh("B".to_owned(), 2, new)
        .map_err(|_| "latest refresh was not admitted after dequeue")?;
    let command = queued.try_recv().map_err(|_| "latest refresh lost")?;
    assert!(matches!(
        command,
        Command::Refresh { request: 2, target, view }
            if target == "B" && view.search == "new"
    ));
    drop(queued);
    assert!(matches!(
        worker.refresh("B".to_owned(), 3, QueueView::default()),
        Err(TrySendError::Disconnected(_))
    ));
    Ok(())
}
