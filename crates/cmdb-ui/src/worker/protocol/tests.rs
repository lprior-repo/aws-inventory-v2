use super::*;
use crate::data::{Counts, Estate, Graph};

#[test]
fn portable_rejection_discards_a_previously_queued_successful_estate() -> Result<(), String> {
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
fn portable_rejection_is_absorbing_for_later_page_success() -> Result<(), String> {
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
-> Result<(), String> {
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
fn returning_to_the_same_filter_does_not_append_the_old_revision() -> Result<(), String> {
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
-> Result<(), String> {
    let revisions = Revisions::default();
    let explore = revisions.explore()?;
    let _refresh = revisions.refresh()?;
    let _selection = revisions.expand()?;
    assert!(revisions.explore_current(explore));
    Ok(())
}

#[test]
fn given_second_explorer_load_when_first_answers_then_first_is_superseded() -> Result<(), String> {
    let revisions = Revisions::default();
    let first = revisions.explore()?;
    let second = revisions.explore()?;
    assert!(!revisions.explore_current(first));
    assert!(revisions.explore_current(second));
    Ok(())
}
