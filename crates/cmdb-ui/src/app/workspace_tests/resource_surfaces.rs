use super::*;
use crate::dag::estate::EstateMap;
use crate::dag::widget::DagView;
use crate::explore::canvas::{HELD_LIMIT_NOTE, Totals, status_text};

fn visible_hit(contains: impl Fn(Vec2d) -> bool) -> TestResult<Vec2d> {
    (1..480)
        .step_by(3)
        .flat_map(|y| {
            (1..760)
                .step_by(3)
                .map(move |x| dvec2(f64::from(x), f64::from(y)))
        })
        .find(|point| contains(*point))
        .ok_or_else(|| "resource missing from the drawn map".into())
}

fn right_click_map(mode: ViewMode) -> TestResult {
    let (mut cx, mut app) = app()?;
    let rows = vec![row("root"), row("worker")];
    load(&mut app, &mut cx, rows.clone());
    load_estate(
        &mut app,
        &mut cx,
        Estate {
            nodes: rows.into(),
            ..Estate::default()
        },
        None,
    );
    queued(&mut app, |item_app| {
        item_app.set_view_mode(&mut cx, mode);
        if mode == ViewMode::Graph {
            explore(item_app, &mut cx, "root", "worker");
        }
        item_app.refresh(&mut cx);
        Ok(())
    })?;
    let id = if mode == ViewMode::Graph {
        ids!(dag)
    } else {
        ids!(estate_canvas)
    };
    let canvas = app.ui.widget(&mut cx, id);
    let _draw = draw_controls(canvas.clone(), &mut cx, dvec2(760.0, 480.0));
    let point = if mode == ViewMode::Graph {
        let dag = canvas
            .borrow::<DagView>()
            .ok_or("missing relationship canvas")?;
        visible_hit(|point| dag.resource_at(&cx, point).as_deref() == Some("key-worker"))?
    } else {
        let map = canvas
            .borrow::<EstateMap>()
            .ok_or("missing estate canvas")?;
        visible_hit(|point| map.resource_at(&cx, point).as_deref() == Some("key-worker"))?
    };
    let initial = app.selected_row(&mut cx);
    pointer_click(
        &mut app,
        &mut cx,
        pointer_press(point, MouseButton::SECONDARY, 1.0),
    );
    assert!(app.ui.menu_layer(&mut cx, ids!(menus)).is_open());
    assert_eq!(app.selected_row(&mut cx), initial);
    queued(&mut app, |item_app| {
        pick_resource_action(item_app, &mut cx, live_id!(inspect_resource));
        assert_eq!(item_app.view_mode, ViewMode::Table);
        assert_eq!(item_app.filter(&mut cx).query, "id=worker");
        assert!(item_app.resource_menu.is_none());
        Ok(())
    })
}

#[test]
fn right_clicking_a_rendered_relationship_card_opens_the_target_in_inventory() -> TestResult {
    right_click_map(ViewMode::Graph)
}

#[test]
fn right_clicking_a_rendered_estate_resource_opens_the_target_in_inventory() -> TestResult {
    right_click_map(ViewMode::Estate)
}

#[test]
fn compact_explorer_wraps_loaded_counts_and_the_limit_warning_inside_the_bar() -> TestResult {
    let (mut cx, app) = app()?;
    let warning = status_text(
        Totals {
            resources: 599,
            relationships: 834,
            expanded: 22,
            loaded: 10_000,
            loaded_relationships: 14_000,
        },
        true,
        Some(HELD_LIMIT_NOTE),
    );
    let widget = app.ui.widget(&mut cx, ids!(explore_status));
    let label = app.ui.label(&mut cx, ids!(explore_status));
    label.set_text(&mut cx, &warning);
    let _draw = draw_controls(widget.clone(), &mut cx, dvec2(392.0, 128.0));
    let area = widget.area();
    let rect = area.rect(&cx);
    assert_eq!(area.clipped_rect(&cx), rect);
    assert!(rect.size.x > 0.0 && rect.size.x <= 392.0, "{rect:?}");
    assert!(rect.size.y > 30.0 && rect.size.y < 128.0, "{rect:?}");
    assert_eq!(label.borrow().ok_or("missing status label")?.max_lines, 0);
    assert_eq!(label.text(), warning);
    Ok(())
}

fn context_key(app: &mut App, cx: &mut Cx) {
    app.handle_event(
        cx,
        &Event::KeyDown(KeyEvent {
            key_code: KeyCode::F10,
            modifiers: KeyModifiers {
                shift: true,
                ..KeyModifiers::default()
            },
            ..KeyEvent::default()
        }),
    );
}

#[test]
fn keyboard_menu_keeps_the_selection_when_a_pending_pointer_releases_elsewhere() -> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, vec![row("pointer"), row("keyboard")]);
    select(&mut app, &mut cx, "keyboard");
    let _drawn = draw_table(&app, &mut cx);
    let point = dvec2(300.0, 18.0);
    let press = pointer_press(point, MouseButton::SECONDARY, 1.0);
    let release = pointer_release(&press, point);
    assert!(app.drill_event(&mut cx, &Event::MouseDown(press)));
    context_key(&mut app, &mut cx);
    assert!(app.ui.menu_layer(&mut cx, ids!(menus)).is_open());
    assert!(!app.drill_event(&mut cx, &release));
    queued(&mut app, |item_app| {
        pick_resource_action(item_app, &mut cx, live_id!(inspect_resource));
        assert_eq!(item_app.filter(&mut cx).query, "id=keyboard");
        Ok(())
    })
}

#[test]
fn keyboard_and_pointer_menus_do_not_reach_rows_behind_a_palette_or_sql_panel() -> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, vec![row("worker")]);
    app.sync_view(&mut cx);
    let _drawn = draw_table(&app, &mut cx);
    let point = dvec2(300.0, 18.0);
    app.toggle_command_palette(&mut cx);
    for time in [1.0, 2.0] {
        context_key(&mut app, &mut cx);
        pointer_click(
            &mut app,
            &mut cx,
            pointer_press(point, MouseButton::SECONDARY, time),
        );
        assert!(app.resource_menu.is_none());
        assert!(!app.ui.menu_layer(&mut cx, ids!(menus)).is_open());
        if app.palette_open(&mut cx) {
            app.close_command_palette(&mut cx);
            click(&mut app, &mut cx, ids!(sql_toggle));
            assert!(app.sql_action.is_open());
        }
    }
    Ok(())
}
