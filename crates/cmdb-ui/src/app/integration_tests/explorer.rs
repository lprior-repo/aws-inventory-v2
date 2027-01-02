use super::*;
use crate::explore::pending::Purpose;
use crate::worker::ExploreOutcome;

fn unfold_to_limit(app: &mut App, stack: &str) -> TestResult {
    for _ in 0..crate::explore::MAX_NODES {
        if app.explore.unfold(stack) == 0 {
            return Ok(());
        }
    }
    Err("unfold did not reach the node cap".into())
}

fn explorer_row(id: &str) -> Row {
    Row {
        account: "account-a".into(),
        region: "region-a".into(),
        kind: "kind-a".into(),
        id: id.into(),
        name: id.into(),
        key: id.into(),
        record_bytes: None,
        content_hash: None,
        first_seen_ms: None,
        last_changed_ms: None,
        tags: Vec::new(),
        tags_truncated: false,
        tag_observation: None,
    }
}

#[test]
fn given_explorer_with_loads_in_flight_when_worker_restarts_then_explorer_is_empty_and_outbox_idle()
-> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let root = explorer_row("hub");
        app.explore_pending.request(Purpose::Seed, root.clone(), 1);
        app.explore_failed = Some(root.clone());
        app.explore_outbox.offer(
            2,
            exploration::Load {
                row: root.clone(),
                page: None,
                ticket: 2,
            },
        );
        app.explore_outbox.offer(
            3,
            exploration::Load {
                row: root.clone(),
                page: None,
                ticket: 3,
            },
        );
        assert!(!app.explore_outbox.is_idle());

        app.reset_explorer(&mut cx);

        assert!(app.explore.is_empty());
        assert!(app.explore_seed.is_none());
        assert!(app.explore_outbox.is_idle());
        assert!(app.map_history.is_empty());
        assert_eq!(
            app.explore_failed.as_ref().map(|row| row.key.as_str()),
            Some("hub")
        );
        Ok(())
    })
}

fn member(id: &str, kind: &str) -> Row {
    Row {
        kind: kind.into(),
        ..explorer_row(id)
    }
}

fn edge(from: &str, to: &str, label: &str) -> crate::data::Edge {
    crate::data::Edge {
        from: from.into(),
        to: to.into(),
        label: label.into(),
        provenance: "model".into(),
    }
}

fn drawn_resources(app: &App) -> usize {
    app.explore
        .visible()
        .nodes
        .iter()
        .filter(|node| node.stack.is_none())
        .count()
}

fn stacks_of(app: &App, id: &str) -> Vec<String> {
    app.explore
        .neighbour_rows(id)
        .into_iter()
        .filter_map(|row| row.stack)
        .collect()
}

fn seed(app: &mut App, cx: &mut Cx, root: Row, graph: Graph) {
    app.view_mode = ViewMode::Graph;
    app.explore_select_row(cx, root.clone());
    app.explore_ticket = 1;
    app.explore_pending.request(Purpose::Seed, root, 1);
    app.apply_worker_event(
        cx,
        WorkerEvent::ExploreAnswer {
            ticket: 1,
            outcome: ExploreOutcome::Loaded { graph, error: None },
        },
    );
}

fn failure(ticket: u64, root: &str, message: &str) -> WorkerEvent {
    WorkerEvent::ExploreAnswer {
        ticket,
        outcome: ExploreOutcome::Loaded {
            graph: Graph {
                tag_root: Some(root.into()),
                ..Graph::default()
            },
            error: Some(message.into()),
        },
    }
}

#[test]
fn failed_expansion_keeps_the_seed_and_retry_merges_coverage_without_stale_errors() -> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let root = explorer_row("root");
        let branch = member("branch", "kind-b");
        let counts = app.ui.label(&cx, ids!(graph_counts));
        seed(
            &mut app,
            &mut cx,
            root.clone(),
            Graph {
                tag_root: Some(root.key.clone()),
                nodes: vec![root, branch.clone()],
                edges: vec![edge("root", "branch", "uses")],
                postgres_fallback: true,
                ..Graph::default()
            },
        );
        let cached = "2 nodes · 1 relationship · model(1) · direct relationships only";
        assert!(counts.text().ends_with(cached));

        with_gated_worker(&mut app, |item_app| {
            item_app.explore_expand(&mut cx, branch.clone())
        });
        app.apply_worker_event(&mut cx, failure(app.explore_ticket, "branch", "timeout"));
        assert!(counts.text().contains("Expansion failed · timeout"));
        assert!(counts.text().ends_with(cached));
        assert_eq!(drawn_resources(&app), 2);

        app.apply_worker_event(
            &mut cx,
            WorkerEvent::Graph {
                graph: Graph::default(),
                error: Some("stale passive outage".into()),
            },
        );
        assert!(counts.text().contains("Expansion failed · timeout"));
        assert!(!counts.text().contains("stale passive outage"));

        with_gated_worker(&mut app, |item_app| {
            item_app.explore_expand(&mut cx, branch.clone())
        });
        app.apply_worker_event(
            &mut cx,
            WorkerEvent::ExploreAnswer {
                ticket: app.explore_ticket,
                outcome: ExploreOutcome::Loaded {
                    graph: Graph {
                        tag_root: Some(branch.key.clone()),
                        nodes: vec![branch, member("leaf", "kind-c")],
                        edges: vec![edge("branch", "leaf", "uses")],
                        truncated: true,
                        tags_truncated: true,
                        ..Graph::default()
                    },
                    error: None,
                },
            },
        );
        assert_eq!(
            counts.text(),
            "PostgreSQL · 3 nodes · 2 relationships · model(2) · direct relationships only · neighborhood truncated by query limits · tag affiliations truncated by query limits"
        );

        app.explore_reset(&mut cx);
        assert_eq!(counts.text(), format!("PostgreSQL · {cached}"));
        Ok(())
    })
}

#[test]
fn failed_send_cancels_the_ticket_and_start_over_discards_late_expansion_errors() -> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let root = explorer_row("root");
        let counts = app.ui.label(&cx, ids!(graph_counts));
        seed(
            &mut app,
            &mut cx,
            root.clone(),
            Graph {
                tag_root: Some(root.key.clone()),
                nodes: vec![root.clone()],
                ..Graph::default()
            },
        );
        app.explore_expand(&mut cx, root.clone());
        app.apply_worker_event(&mut cx, failure(app.explore_ticket, "root", "cancelled"));
        assert!(counts.text().contains("inventory worker is not running"));
        assert!(counts.text().ends_with("1 node · 0 relationships"));

        with_gated_worker(&mut app, |item_app| item_app.explore_expand(&mut cx, root));
        let ticket = app.explore_ticket;
        app.explore_reset(&mut cx);
        app.apply_worker_event(&mut cx, failure(ticket, "root", "obsolete"));
        assert_eq!(counts.text(), "PostgreSQL · 1 node · 0 relationships");
        Ok(())
    })
}

#[test]
fn folded_stack_connectors_do_not_count_as_relationships_or_model_evidence() -> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let root = explorer_row("root");
        let mut graph = Graph {
            tag_root: Some(root.key.clone()),
            nodes: vec![root.clone()],
            ..Graph::default()
        };
        for index in 0..13 {
            let child = member(&format!("child-{index}"), "kind-b");
            graph.edges.push(edge("root", &child.key, "uses"));
            graph.nodes.push(child);
        }
        seed(&mut app, &mut cx, root, graph);
        let counts = app.ui.label(&cx, ids!(graph_counts));
        assert_eq!(
            counts.text(),
            "PostgreSQL · 10 nodes (1 group) · 8 relationships · model(8)"
        );
        app.map_direction = crate::map_filter::Direction::Outgoing;
        app.refresh(&mut cx);
        assert!(counts.text().ends_with("showing 8 matching edges"));

        app.map_direction = crate::map_filter::Direction::All;
        let stack = stacks_of(&app, "root").pop().ok_or("missing stack")?;
        app.explore_unfold(&mut cx, &stack);
        assert_eq!(
            counts.text(),
            "PostgreSQL · 14 nodes · 13 relationships · model(13)"
        );
        Ok(())
    })
}

#[test]
fn narrowing_closes_the_actual_panel_and_allows_reopening_without_a_reload() -> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        app.window_width = 1_440.0;
        let root = explorer_row("root");
        seed(
            &mut app,
            &mut cx,
            root.clone(),
            Graph {
                tag_root: Some(root.key.clone()),
                nodes: vec![root],
                ..Graph::default()
            },
        );
        let panel = app.ui.widget(&cx, ids!(explore_panel));
        let toggle = app.ui.widget(&cx, ids!(explore_panel_toggle));
        assert!(panel.visible());
        app.window_width = 960.0;
        app.compact_layout = true;
        app.resize_explore_panel(&mut cx, 1_440.0);
        assert!(!panel.visible());
        assert!(toggle.visible());
        let actions = cx.capture_actions(|inner_cx| {
            inner_cx.widget_action(
                toggle.widget_uid(),
                ButtonAction::Clicked(Default::default()),
            )
        });
        app.handle_explore_actions(&mut cx, &actions);
        assert!(panel.visible());
        app.window_width = 955.0;
        app.resize_explore_panel(&mut cx, 960.0);
        assert!(panel.visible());
        app.toggle_map_focus(&mut cx);
        assert!(!panel.visible());
        assert!(!toggle.visible());
        app.handle_event(
            &mut cx,
            &Event::KeyDown(KeyEvent {
                key_code: KeyCode::Escape,
                ..KeyEvent::default()
            }),
        );
        assert!(panel.visible());
        assert!(toggle.visible());
        app.handle_explore_actions(&mut cx, &actions);
        assert!(!panel.visible());
        app.window_width = 1_440.0;
        app.resize_explore_panel(&mut cx, 955.0);
        assert!(!panel.visible());
        Ok(())
    })
}

#[test]
fn hiding_the_only_kind_explains_how_to_restore_it_in_legend() -> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let root = explorer_row("isolated");
        seed(
            &mut app,
            &mut cx,
            root.clone(),
            Graph {
                tag_root: Some(root.key.clone()),
                nodes: vec![root],
                tags_truncated: true,
                ..Graph::default()
            },
        );
        let counts = app.ui.label(&cx, ids!(graph_counts));
        let toggle = app.ui.button(&cx, ids!(legend_kind_0));
        let actions = cx.capture_actions(|inner_cx| {
            inner_cx.widget_action(
                toggle.widget_uid(),
                ButtonAction::Clicked(Default::default()),
            )
        });
        app.handle_explore_actions(&mut cx, &actions);
        assert!(selected(&app, &mut cx).is_none());
        assert_eq!(
            counts.text(),
            "PostgreSQL · All nodes hidden · Show a resource kind in Legend · tag affiliations truncated by query limits"
        );
        app.handle_explore_actions(&mut cx, &actions);
        assert_eq!(
            counts.text(),
            "PostgreSQL · 1 node · 0 relationships · tag affiliations truncated by query limits"
        );
        Ok(())
    })
}

#[test]
fn given_neighbour_pruned_by_collapse_when_start_over_then_its_row_returns() -> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let root = explorer_row("R");
        let graph = Graph {
            tag_root: Some("R".into()),
            nodes: vec![root.clone(), member("Y", "kind-y")],
            edges: vec![edge("R", "Y", "uses")],
            ..Graph::default()
        };
        app.explore_pending.request(Purpose::Seed, root.clone(), 1);
        app.apply_explore_outcome(
            &mut cx,
            1,
            crate::worker::ExploreOutcome::Loaded { graph, error: None },
        );
        app.explore_collapse(&mut cx, "R");
        assert!(!app.explore.contains("Y"), "collapse removes Y");
        assert!(
            !app.explore_rows.contains_key("Y"),
            "collapse prunes Y's row"
        );

        app.explore_reset(&mut cx);

        assert!(app.explore.contains("Y"));
        assert!(
            app.explore_rows.contains_key("Y"),
            "Start over restores the seed's rows so Y can be selected and expanded"
        );
        Ok(())
    })
}

#[test]
fn given_capacity_freed_after_a_cut_unfold_when_bulk_add_then_the_stack_unfolds() -> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let root = explorer_row("R");
        let branch = member("Y", "kind-y");
        let sb: Vec<Row> = (0..310)
            .map(|index| member(&format!("b-{index:03}"), "kind-m"))
            .collect();
        let mut nodes = vec![root.clone(), branch.clone()];
        nodes.extend(sb.iter().cloned());
        let mut edges = vec![edge("R", "Y", "uses")];
        edges.extend(sb.iter().map(|member| edge("R", &member.key, "owns")));
        let seed = Graph {
            tag_root: Some("R".into()),
            nodes,
            edges,
            ..Graph::default()
        };
        app.explore_pending.request(Purpose::Seed, root.clone(), 1);
        app.apply_explore_outcome(
            &mut cx,
            1,
            crate::worker::ExploreOutcome::Loaded {
                graph: seed,
                error: None,
            },
        );

        let sa: Vec<Row> = (0..299)
            .map(|index| member(&format!("a-{index:03}"), "kind-m"))
            .collect();
        let mut nodes_copy = vec![branch.clone()];
        nodes_copy.extend(sa.iter().cloned());
        let next_edges = sa
            .iter()
            .map(|member| edge("Y", &member.key, "uses"))
            .collect();
        let expand = Graph {
            tag_root: Some("Y".into()),
            nodes: nodes_copy,
            edges: next_edges,
            ..Graph::default()
        };
        app.explore_pending
            .request(Purpose::Expand, branch.clone(), 2);
        app.apply_explore_outcome(
            &mut cx,
            2,
            crate::worker::ExploreOutcome::Loaded {
                graph: expand,
                error: None,
            },
        );

        let sa_stack = stacks_of(&app, "Y").remove(0);
        let sb_stack = stacks_of(&app, "R").remove(0);
        unfold_to_limit(&mut app, &sa_stack)?;
        unfold_to_limit(&mut app, &sb_stack)?;
        assert!(app.explore.at_limit(), "the cap cut the last unfold short");
        let at_cap = drawn_resources(&app);

        app.explore_collapse(&mut cx, "Y");
        let freed = drawn_resources(&app);
        assert!(freed < at_cap, "collapse frees Y's branch");

        app.explore_unfold_all(&mut cx, vec![sb_stack]);

        assert!(
            drawn_resources(&app) > freed,
            "the bulk add unfolds the stack despite the stale limit"
        );
        Ok(())
    })
}

#[test]
fn given_seed_superseded_by_a_second_explorer_load_when_answer_arrives_then_retry_is_offered()
-> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let root = explorer_row("hub");
        app.explore_pending.request(Purpose::Seed, root.clone(), 7);

        app.apply_explore_outcome(&mut cx, 7, ExploreOutcome::Superseded);

        assert!(app.explore_pending.take(7).is_none());
        assert!(app.explore.is_empty());
        assert_eq!(
            app.explore_failed.as_ref().map(|row| row.key.as_str()),
            Some("hub")
        );
        assert!(app.explore_outbox.is_idle());
        Ok(())
    })
}

#[test]
fn replacement_drops_a_departed_root_and_ignores_its_late_response() -> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let old = explorer_row("old");
        let new = explorer_row("new");
        let prior = Graph {
            tag_root: Some(old.key.clone()),
            nodes: vec![old.clone()],
            ..Graph::default()
        };
        let hood = crate::explore::canvas::seed_hood(&prior, &old);
        app.explore.seed(&hood);
        app.explore_seed = Some(hood);
        app.explore_rows.insert(old.key.clone(), old.clone());
        app.explore_seed_rows = app.explore_rows.clone();
        app.explore_failed = Some(old.clone());
        app.explore_stack = Some("stack".into());
        app.map_history.push_back(old.clone());
        app.inventory_return_key = Some(old.key.clone());
        app.explore_pending.request(Purpose::Expand, old.clone(), 4);
        app.explore_select_row(&mut cx, old);
        app.replace_explorer_scope(&mut cx, &[new], true);
        assert!(app.explore.is_empty());
        assert!(app.explore_seed.is_none());
        assert!(app.explore_rows.is_empty() && app.explore_seed_rows.is_empty());
        assert!(app.explore_failed.is_none() && app.explore_stack.is_none());
        assert!(app.map_history.is_empty() && app.inventory_return_key.is_none());
        assert!(selected(&app, &mut cx).is_none());
        app.apply_explore_outcome(
            &mut cx,
            4,
            ExploreOutcome::Loaded {
                graph: Graph {
                    tag_root: None,
                    ..prior
                },
                error: None,
            },
        );
        assert!(app.explore.is_empty());
        assert!(graph(&app, &mut cx).nodes.is_empty());
        Ok(())
    })
}

#[test]
fn refresh_rebinds_an_inflight_root_to_the_new_row_and_drops_it_on_error() -> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let (worker, _probe) = crate::worker::tests::expansion_probe();
        app.worker = Some(worker);
        let old = explorer_row("kept");
        app.explore_ticket = 4;
        app.explore_pending.request(Purpose::Seed, old.clone(), 4);
        let current = Row {
            name: "new name".into(),
            ..old.clone()
        };
        app.replace_explorer_scope(&mut cx, std::slice::from_ref(&current), true);
        assert_eq!(app.explore_ticket, 5);
        assert_eq!(app.explore_pending.waiting_seed().as_ref(), Some(&current));
        app.apply_explore_outcome(&mut cx, 4, ExploreOutcome::Superseded);
        assert!(app.explore_failed.is_none());
        assert_eq!(app.explore_pending.waiting_seed().as_ref(), Some(&current));
        app.replace_explorer_scope(&mut cx, &[current], false);
        assert!(app.explore_pending.waiting_seed().is_none());
        assert!(app.explore_outbox.is_idle());
        assert!(app.explore_failed.is_none());
        Ok(())
    })
}
