#![expect(
    clippy::panic_in_result_fn,
    reason = "tests compare delivered events after fallible revision allocation"
)]

use super::*;
use crate::data::{Counts, Estate, Graph};

type BoxError = Box<dyn std::error::Error>;

#[test]
fn portable_rejection_discards_a_previously_queued_successful_estate() -> Result<(), BoxError> {
    let revisions = Revisions::default();
    let revision = revisions.refresh()?;
    let events = current_events(
        [
            Output {
                revision: Some(revision),
                event: WorkerEvent::Snapshot {
                    counts: Counts {
                        resources: 1,
                        ..Counts::default()
                    },
                    rows: Vec::new(),
                    total: 1,
                    has_more: false,
                    error: None,
                },
            },
            Output {
                revision: None,
                event: WorkerEvent::Estate {
                    estate: Estate::default(),
                    error: None,
                },
            },
            Output {
                revision: Some(revision),
                event: WorkerEvent::PortableRejected {
                    error: "failed tag read visible".to_owned(),
                    preserve_view: false,
                },
            },
        ]
        .into_iter(),
        &revisions,
    );
    assert!(matches!(
        events.as_slice(),
        [WorkerEvent::PortableRejected {
            preserve_view: false,
            ..
        }]
    ));
    Ok(())
}

#[test]
fn portable_rejection_is_absorbing_for_later_page_success() -> Result<(), BoxError> {
    let revisions = Revisions::default();
    let revision = revisions.refresh()?;
    let events = current_events(
        [
            Output {
                revision: Some(revision),
                event: WorkerEvent::PortableRejected {
                    error: "failed tag read visible".to_owned(),
                    preserve_view: false,
                },
            },
            Output {
                revision: Some(revision),
                event: WorkerEvent::Snapshot {
                    counts: Counts {
                        resources: 1,
                        ..Counts::default()
                    },
                    rows: Vec::new(),
                    total: 1,
                    has_more: true,
                    error: None,
                },
            },
            Output {
                revision: Some(revision),
                event: WorkerEvent::PageMore {
                    filter: Filter::default(),
                    rows: Vec::new(),
                    has_more: false,
                    error: None,
                },
            },
            Output {
                revision: None,
                event: WorkerEvent::Estate {
                    estate: Estate::default(),
                    error: None,
                },
            },
        ]
        .into_iter(),
        &revisions,
    );
    assert!(matches!(
        events.as_slice(),
        [WorkerEvent::PortableRejected {
            preserve_view: false,
            ..
        }]
    ));
    Ok(())
}

#[test]
fn given_new_page_and_newer_selection_when_draining_then_access_status_uses_graph_fence_without_resurrecting_old_graph()
-> Result<(), BoxError> {
    let revisions = Revisions::default();
    let page = revisions.refresh()?;
    let selection = revisions.expand()?;
    assert!(selection > page);
    let events = current_events(
        [
            Output {
                revision: Some(selection),
                event: WorkerEvent::GraphStatus {
                    error: Some("current selection transport".into()),
                },
            },
            Output {
                revision: Some(page),
                event: WorkerEvent::GraphStatus {
                    error: Some("obsolete refresh configuration".into()),
                },
            },
            Output {
                revision: Some(page),
                event: WorkerEvent::Graph {
                    graph: Graph::default(),
                    error: Some("obsolete selection query".into()),
                },
            },
            Output {
                revision: Some(page),
                event: WorkerEvent::Snapshot {
                    counts: Counts::default(),
                    rows: vec![],
                    total: 0,
                    has_more: false,
                    error: None,
                },
            },
        ]
        .into_iter(),
        &revisions,
    );
    assert_eq!(events.len(), 2);
    assert!(
        matches!(events.first(), Some(WorkerEvent::GraphStatus { error: Some(error) }) if error == "current selection transport")
    );
    assert!(matches!(
        events.last(),
        Some(WorkerEvent::Snapshot {
            total: 0,
            error: None,
            ..
        })
    ));
    Ok(())
}

#[test]
fn given_harness_graph_when_draining_then_current_graph_payload_is_preserved() {
    let revisions = Revisions::default();
    let output = Output {
        revision: Some(0),
        event: WorkerEvent::HarnessGraph {
            graph: crate::dag::graph::DagGraph::default(),
            resources: 500,
            edges: 0,
        },
    };
    let events = current_events([output].into_iter(), &revisions);
    assert!(matches!(
        events.last(),
        Some(WorkerEvent::HarnessGraph {
            resources: 500,
            edges: 0,
            ..
        })
    ));
}

#[test]
fn returning_to_the_same_filter_does_not_append_the_old_revision() -> Result<(), BoxError> {
    let revisions = Revisions::default();
    let old = revisions.refresh()?;
    revisions.refresh()?;
    let current = revisions.refresh()?;
    revisions.expand()?;
    let page = |revision, has_more| Output {
        revision: Some(revision),
        event: WorkerEvent::PageMore {
            filter: Filter::default(),
            rows: Vec::new(),
            has_more,
            error: None,
        },
    };
    let events = current_events(
        [page(current, false), page(old, true)].into_iter(),
        &revisions,
    );
    assert!(matches!(
        events.as_slice(),
        [WorkerEvent::PageMore {
            has_more: false,
            ..
        }]
    ));
    Ok(())
}

#[test]
fn given_refresh_and_plain_expansion_when_explorer_load_in_flight_then_its_revision_stays_current()
-> Result<(), BoxError> {
    let revisions = Revisions::default();
    let explore = revisions.explore()?;
    let _refresh = revisions.refresh()?;
    let _selection = revisions.expand()?;
    assert!(revisions.explore_current(explore));
    Ok(())
}

#[test]
fn given_second_explorer_load_when_first_answers_then_first_is_superseded() -> Result<(), BoxError>
{
    let revisions = Revisions::default();
    let first = revisions.explore()?;
    let second = revisions.explore()?;
    assert!(!revisions.explore_current(first));
    assert!(revisions.explore_current(second));
    Ok(())
}

#[tokio::test]
async fn new_refresh_interrupts_initial_work_without_waiting_for_an_io_timeout()
-> Result<(), BoxError> {
    let revisions = Revisions::default();
    let initial = revisions.while_current(Scope::Page, 0, std::future::pending::<()>());
    let refresh = async {
        tokio::task::yield_now().await;
        revisions.refresh()
    };
    let (result, revision) = tokio::time::timeout(std::time::Duration::from_secs(1), async {
        tokio::join!(initial, refresh)
    })
    .await
    .map_err(|_| "refresh did not wake the blocked worker")?;
    assert_eq!(result, None);
    assert_eq!(revisions.page(), revision?);
    Ok(())
}

#[tokio::test]
async fn new_selection_interrupts_the_old_graph_but_keeps_the_page_loading() -> Result<(), BoxError>
{
    let revisions = Revisions::default();
    let page = revisions.refresh()?;
    let graph = revisions.while_current(Scope::Graph, page, std::future::pending::<()>());
    let load = revisions.while_current(Scope::Page, page, async {
        let selected = revisions.expand()?;
        tokio::task::yield_now().await;
        Ok::<_, BoxError>(selected)
    });
    let (prior, current) = tokio::time::timeout(std::time::Duration::from_secs(1), async {
        tokio::join!(graph, load)
    })
    .await
    .map_err(|_| "selection did not wake the blocked worker")?;
    assert_eq!(prior, None);
    let selected = current.ok_or("page cancelled by selection")??;
    assert_eq!(
        revisions
            .while_current(Scope::Graph, selected, async { 1 })
            .await,
        Some(1)
    );
    assert_eq!(
        revisions
            .while_current(Scope::Graph, page, async { 2 })
            .await,
        None
    );
    Ok(())
}

fn snapshot(revision: u64, error: Option<String>) -> Output {
    Output {
        revision: Some(revision),
        event: WorkerEvent::Snapshot {
            counts: Counts::default(),
            rows: Vec::new(),
            total: 0,
            has_more: false,
            error,
        },
    }
}

fn shared_estate() -> Output {
    Output {
        revision: None,
        event: WorkerEvent::Estate {
            estate: Estate::default(),
            error: None,
        },
    }
}

#[test]
fn failed_refresh_discards_surrounding_estate_and_page_results() -> Result<(), BoxError> {
    let revisions = Revisions::default();
    let old = revisions.refresh()?;
    let current = revisions.refresh()?;
    let page = || Output {
        revision: Some(current),
        event: WorkerEvent::PageMore {
            filter: Filter::default(),
            rows: Vec::new(),
            has_more: false,
            error: None,
        },
    };
    let failure = || snapshot(current, Some("snapshot unavailable".into()));
    for batch in [
        vec![snapshot(old, None), shared_estate(), page(), failure()],
        vec![failure(), shared_estate(), page(), snapshot(current, None)],
    ] {
        let events = current_events(batch.into_iter(), &revisions);
        assert!(matches!(
            events.as_slice(),
            [WorkerEvent::Snapshot {error: Some(error), ..}] if error == "snapshot unavailable"
        ));
    }
    Ok(())
}

#[test]
fn an_obsolete_failure_does_not_erase_the_estate_of_a_successful_filter() -> Result<(), BoxError> {
    let revisions = Revisions::default();
    let old = revisions.refresh()?;
    let current = revisions.refresh()?;
    let events = current_events(
        [
            shared_estate(),
            snapshot(current, None),
            snapshot(old, Some("obsolete".into())),
        ]
        .into_iter(),
        &revisions,
    );
    assert!(matches!(
        events.as_slice(),
        [
            WorkerEvent::Snapshot { error: None, .. },
            WorkerEvent::Estate { error: None, .. }
        ]
    ));
    Ok(())
}

fn replacement(id: &str) -> Output {
    Output {
        revision: None,
        event: WorkerEvent::Estate {
            estate: Estate {
                nodes: vec![crate::data::Row {
                    id: id.into(),
                    ..Default::default()
                }]
                .into(),
                ..Default::default()
            },
            error: None,
        },
    }
}

fn paired(events: &[WorkerEvent], expected: &str) -> bool {
    matches!(events,
        [WorkerEvent::Snapshot { error: None, .. }, WorkerEvent::Estate { estate, error: None }]
            if estate.nodes.first().is_some_and(|row| row.id == expected))
}

#[test]
fn a_class_switch_waits_for_its_page_and_replaces_the_old_queued_estate() -> Result<(), BoxError> {
    let revisions = Revisions::default();
    let deployed = revisions.refresh()?;
    let filtered = revisions.refresh()?;
    assert!(
        current_events(
            [replacement("with-benchmarks"), snapshot(deployed, None)].into_iter(),
            &revisions
        )
        .is_empty()
    );
    assert!(current_events([replacement("without-benchmarks")].into_iter(), &revisions).is_empty());
    let events = current_events([snapshot(filtered, None)].into_iter(), &revisions);
    assert!(paired(&events, "without-benchmarks"));
    let same = revisions.refresh()?;
    assert!(matches!(
        current_events([snapshot(same, None)].into_iter(), &revisions).as_slice(),
        [WorkerEvent::Snapshot { .. }]
    ));
    Ok(())
}

#[test]
fn superseded_filter_or_cancelled_class_change_reuses_committed_estate_once() -> Result<(), BoxError>
{
    for switch_back in [false, true] {
        let revisions = Revisions::default();
        let first = revisions.refresh()?;
        assert!(current_events([replacement("original")].into_iter(), &revisions).is_empty());
        if switch_back {
            revisions.refresh()?;
        }
        let latest = revisions.refresh()?;
        assert!(current_events([snapshot(first, None)].into_iter(), &revisions).is_empty());
        let events = current_events([snapshot(latest, None)].into_iter(), &revisions);
        assert!(paired(&events, "original"));
        assert!(current_events(std::iter::empty(), &revisions).is_empty());
    }
    Ok(())
}

#[test]
fn a_failed_or_rejected_refresh_purges_pending_estate_across_drains() -> Result<(), BoxError> {
    for portable in [false, true] {
        let revisions = Revisions::default();
        let first = revisions.refresh()?;
        assert!(current_events([replacement("stale")].into_iter(), &revisions).is_empty());
        let failure = if portable {
            Output {
                revision: Some(first),
                event: WorkerEvent::PortableRejected {
                    preserve_view: false,
                    error: "rejected".into(),
                },
            }
        } else {
            snapshot(first, Some("refresh failed".into()))
        };
        assert_eq!(current_events([failure].into_iter(), &revisions).len(), 1);
        let next = revisions.refresh()?;
        assert!(matches!(
            current_events([snapshot(next, None)].into_iter(), &revisions).as_slice(),
            [WorkerEvent::Snapshot { .. }]
        ));
    }
    Ok(())
}
