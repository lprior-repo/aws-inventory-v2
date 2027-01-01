use super::*;
use crate::app::workspace::tests::{
    draw_table, pick_resource_action, pointer_click, pointer_press,
};
use crate::data::RecordClass;
use inventory_deployment::{ClassifyError, Deployment, Evidence, Stored};

fn deployment(
    stored: Stored<'_>,
    _: inventory_core::catalog::Catalog<'_>,
    _: &Evidence,
) -> Result<Deployment, ClassifyError> {
    Ok(if stored.id == "excluded" {
        Deployment::Excluded
    } else {
        Deployment::Deployed
    })
}

fn row_point(app: &App, cx: &mut Cx, id: &str) -> TestResult<Vec2d> {
    let widget = app.table(cx);
    let table = widget.borrow::<ResourceTable>().ok_or("missing table")?;
    let target = table
        .display_rows()
        .find(|row| row.id == id)
        .ok_or("missing row")?;
    (1..180)
        .map(|y| dvec2(300.0, f64::from(y)))
        .find(|point| table.resource_at(cx, *point).as_ref() == Some(&target.key))
        .ok_or_else(|| "row has no visible hit area".into())
}

fn menu_case(app: &mut App, cx: &mut Cx) -> TestResult {
    let deployed_only = crate::data::deployed_only();
    let (initial, filtered) = if deployed_only {
        ("2 deployed", "1 of 2 deployed")
    } else {
        (
            "2 deployed · 1 metadata record",
            "1 of 2 deployed · 1 metadata record",
        )
    };
    wait_for(app, cx, |item_app, item_cx| {
        status(item_app, item_cx) == initial
    })?;
    let before = selected(app, cx).ok_or("no initial selection")?;
    let target = match before.id.as_str() {
        "alpha" => "beta",
        "beta" => "alpha",
        _ => return Err("excluded row appeared in the deployed table".into()),
    };
    let _drawn = draw_table(app, cx);
    let point = row_point(app, cx, target)?;
    pointer_click(app, cx, pointer_press(point, MouseButton::SECONDARY, 1.0));
    assert!(app.ui.menu_layer(cx, ids!(menus)).is_open());
    assert_eq!(selected(app, cx), Some(before));
    pick_resource_action(app, cx, live_id!(inspect_resource));
    let expected = Filter {
        class: RecordClass::Deployed,
        account: Some(ACCOUNT.into()),
        region: Some(REGION.into()),
        kind: Some(KIND.into()),
        query: format!("id={target}"),
        ..Filter::default()
    };
    assert_eq!(app.filter(cx), expected);
    wait_for(app, cx, |item_app, item_cx| {
        status(item_app, item_cx) == filtered
            && selected(item_app, item_cx).is_some_and(|row| row.id == target)
    })?;
    assert!(!app.ui.menu_layer(cx, ids!(menus)).is_open());
    if !deployed_only {
        app.open_inventory_filter(
            cx,
            Filter {
                class: RecordClass::All,
                ..Filter::default()
            },
        );
        wait_for(app, cx, |item_app, item_cx| {
            status(item_app, item_cx) == "3 of 3 inventory records"
        })?;
        let _all = draw_table(app, cx);
        let resolved_before = selected(app, cx).ok_or("no selection in All")?;
        let other = if resolved_before.id == "alpha" {
            "beta"
        } else {
            "alpha"
        };
        let metadata = row_point(app, cx, "excluded")?;
        pointer_click(
            app,
            cx,
            pointer_press(metadata, MouseButton::SECONDARY, 1.2),
        );
        assert!(!app.ui.menu_layer(cx, ids!(menus)).is_open());
        let resolved_point = row_point(app, cx, other)?;
        pointer_click(
            app,
            cx,
            pointer_press(resolved_point, MouseButton::SECONDARY, 1.4),
        );
        assert!(app.ui.menu_layer(cx, ids!(menus)).is_open());
        assert_eq!(selected(app, cx), Some(resolved_before));
        pick_resource_action(app, cx, live_id!(inspect_resource));
        assert_eq!(app.filter(cx).class, RecordClass::All);
        assert_eq!(app.filter(cx).query, format!("id={other}"));
        wait_for(app, cx, |item_app, item_cx| {
            status(item_app, item_cx) == "1 of 3 inventory records"
                && selected(item_app, item_cx).is_some_and(|row| row.id == other)
        })?;
    }
    app.open_inventory_filter(
        cx,
        Filter {
            class: RecordClass::Excluded,
            ..Filter::default()
        },
    );
    if deployed_only {
        assert_eq!(app.filter(cx), expected);
        assert_eq!(status(app, cx), filtered);
        assert!(selected(app, cx).is_some_and(|row| row.id == target));
        assert!(app.resource_menu.is_none());
        assert!(!app.ui.menu_layer(cx, ids!(menus)).is_open());
        return Ok(());
    }
    wait_for(app, cx, |item_app, item_cx| {
        selected(item_app, item_cx).is_some_and(|row| row.id == "excluded")
    })?;
    let _redrawn = draw_table(app, cx);
    let resolved_point = row_point(app, cx, "excluded")?;
    pointer_click(
        app,
        cx,
        pointer_press(resolved_point, MouseButton::SECONDARY, 2.0),
    );
    assert!(!app.ui.menu_layer(cx, ids!(menus)).is_open());
    assert!(app.resource_menu.is_none());
    assert_eq!(app.filter(cx).class, RecordClass::Excluded);
    Ok(())
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn secondary_click_uses_the_hit_deployed_row_and_rejects_the_excluded_row() -> TestResult {
    supervised(|| {
        let runtime = runtime()?;
        let fixture = runtime.block_on(Fixture::new())?;
        let result = (|| {
            runtime.block_on(fixture.commit(
                "menu",
                ACCOUNT,
                REGION,
                &[
                    ("alpha", "Primary"),
                    ("beta", "Secondary"),
                    ("excluded", "Excluded"),
                ],
                &[],
                1,
            ))?;
            let (mut cx, mut app) = app()?;
            app.start_worker_with_config(
                &mut cx,
                WorkerConfig {
                    database: Some(fixture.url().to_owned()),
                    deployment,
                    ..WorkerConfig::default()
                },
            );
            let result = menu_case(&mut app, &mut cx);
            shutdown(&mut app, &mut cx);
            result
        })();
        runtime.block_on(fixture.finish())?;
        result
    })
}
