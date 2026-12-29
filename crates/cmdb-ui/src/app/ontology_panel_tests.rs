use super::*;
use crate::data::Edge;
use crate::ontology::ui::KindPanel;

const LAMBDA: &str = "AWS::Lambda::Function";
const ROLE: &str = "AWS::IAM::Role";

fn functions(count: usize) -> Estate {
    let role = Row {
        kind: ROLE.into(),
        region: "global".into(),
        name: "Shared name".into(),
        ..row("service-role")
    };
    let mut rows: Vec<_> = (0..count)
        .map(|n| Row {
            kind: LAMBDA.into(),
            name: "Shared name".into(),
            ..row(&format!("function-{n:02}"))
        })
        .collect();
    let edges = rows
        .iter()
        .map(|function| Edge {
            from: function.key.clone(),
            to: role.key.clone(),
            label: "ASSUMES_ROLE".into(),
            provenance: "reviewed-rule".into(),
        })
        .collect();
    rows.push(role);
    Estate {
        nodes: rows.into(),
        edges,
        ..Estate::default()
    }
}

fn project(app: &mut App, cx: &mut Cx, estate: Estate) {
    let (model, directory) = crate::app::tag_schema::dependencies(&estate);
    app.ontology.directory = Some((estate.nodes.clone(), directory));
    if let Some(mut table) = app.table(cx).borrow_mut::<ResourceTable>() {
        table.apply_estate(cx, estate, None);
    }
    app.apply_ontology_event(cx, model, Vec::new(), None);
}

fn open() -> TestResult<(Cx, App)> {
    let (mut cx, mut app) = app()?;
    app.view_mode = ViewMode::Ontology;
    app.sync_view(&mut cx);
    app.ontology.selection.kind = Some(LAMBDA.into());
    project(&mut app, &mut cx, functions(23));
    assert!(app.ui.widget(&mut cx, ids!(ontology_relations)).visible());
    Ok((cx, app))
}

fn action(app: &mut App, cx: &mut Cx, path: &[LiveId]) {
    let button = app.ui.button(cx, path);
    assert!(button.visible(), "{path:?}");
    let actions = cx.capture_actions(|cx| {
        cx.widget_action(
            button.widget_uid(),
            ButtonAction::Clicked(Default::default()),
        )
    });
    app.handle_ontology_actions(cx, &actions);
}

#[test]
fn last_pair_has_distinct_menu_targets_for_identical_display_names() -> TestResult {
    for (path, expected, region, kind) in [
        (ids!(ontology_explore_2), "function-22", "us-east-1", LAMBDA),
        (ids!(ontology_destination_2), "service-role", "global", ROLE),
    ] {
        let (mut cx, mut app) = open()?;
        action(&mut app, &mut cx, ids!(ontology_relation_name_0));
        action(&mut app, &mut cx, ids!(ontology_members_last));
        assert_eq!(
            label(&app, &mut cx, ids!(ontology_members_range)),
            "21–23 of 23"
        );
        let panel = app.ui.widget(&mut cx, ids!(ontology_panel));
        let _frame = draw_controls(panel, &mut cx, dvec2(380., 800.));
        let button = app.ui.widget(&mut cx, path);
        let bounds = button.area().clipped_rect(&cx);
        assert!(bounds.size.y > 5.0);
        let point = bounds.pos + bounds.size * 0.5;
        let key = row(expected).key;
        assert_eq!(app.ontology_target(&mut cx, point), Some(key));
        pointer_click(
            &mut app,
            &mut cx,
            pointer_press(point, MouseButton::SECONDARY, 1.0),
        );
        assert!(app.ui.menu_layer(&mut cx, ids!(menus)).is_open());
        queued(&mut app, |app| {
            pick_resource_action(app, &mut cx, live_id!(inspect_resource));
            let selected = app.filter(&mut cx);
            assert_eq!(selected.region.as_deref(), Some(region));
            assert_eq!(selected.kind.as_deref(), Some(kind));
            assert_eq!(selected.query, format!("id={expected}"));
            assert_eq!(app.view_mode, ViewMode::Table);
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn panel_toggles_preserve_the_list_and_back_restores_search_and_page() -> TestResult {
    let (mut cx, mut app) = open()?;
    action(&mut app, &mut cx, ids!(ontology_toggle_members));
    assert!(!app.ui.widget(&mut cx, ids!(ontology_relations)).visible());
    assert_eq!(app.ontology.panel, KindPanel::Members);
    app.ontology.resource_query = "Shared name".into();
    action(&mut app, &mut cx, ids!(ontology_members_next));
    action(&mut app, &mut cx, ids!(ontology_toggle_members));
    assert!(app.ui.widget(&mut cx, ids!(ontology_relations)).visible());
    action(&mut app, &mut cx, ids!(ontology_relation_name_0));
    assert!(app.ontology.resource_query.is_empty());
    action(&mut app, &mut cx, ids!(ontology_members_last));
    assert_eq!(app.ontology.resource_page, 2);
    action(&mut app, &mut cx, ids!(ontology_back));
    assert_eq!(app.ontology.resource_query, "Shared name");
    assert_eq!(app.ontology.resource_page, 1);
    assert_eq!(app.ontology.panel, KindPanel::Connections);
    assert_eq!(
        app.ui
            .text_input(&mut cx, ids!(ontology_member_search))
            .text(),
        "Shared name"
    );
    assert_eq!(
        label(&app, &mut cx, ids!(ontology_members_range)),
        "11–20 of 23"
    );
    Ok(())
}

#[test]
fn reloading_filtered_kinds_preserves_the_relation_and_clamps_a_shrinking_last_page() -> TestResult
{
    let (mut cx, mut app) = open()?;
    app.ontology.find_query = "Function".into();
    action(&mut app, &mut cx, ids!(ontology_relation_name_0));
    action(&mut app, &mut cx, ids!(ontology_members_last));
    project(&mut app, &mut cx, functions(23));
    assert!(app.ontology.selection.relation.is_some());
    assert_eq!(app.ontology.resource_page, 2);
    project(&mut app, &mut cx, functions(11));
    assert_eq!(app.ontology.resource_page, 1);
    assert_eq!(app.ontology.targets.len(), 1);
    assert_eq!(
        app.ontology
            .targets
            .first()
            .and_then(Option::as_ref)
            .map(|r| r.id.as_str()),
        Some("function-10")
    );
    project(&mut app, &mut cx, functions(0));
    assert!(app.ontology.selection.relation.is_none());
    assert!(app.ontology.destinations.is_empty());
    assert!(app.ontology.return_selection.is_none());
    Ok(())
}
