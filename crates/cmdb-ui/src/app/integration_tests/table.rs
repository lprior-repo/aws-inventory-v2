use super::*;
use crate::data::{Counts, Facet, Filter};
use crate::table::{ChangedWithin, now_ms};
use crate::workflows::{SavedView, Workspace};

fn row(id: &str, kind: &str) -> Row {
    Row {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        kind: kind.to_owned(),
        id: id.to_owned(),
        name: id.to_owned(),
        key: format!("key-{id}"),
        record_bytes: Some(8),
        content_hash: Some("stored-hash".to_owned()),
        first_seen_ms: None,
        last_changed_ms: None,
        tags: Vec::new(),
        tags_truncated: false,
        tag_observation: None,
    }
}

fn rows(ids: &[&str]) -> Vec<Row> {
    ids.iter().map(|id| row(id, "AWS::EC2::VPC")).collect()
}

fn with_table<T>(
    app: &App,
    cx: &mut Cx,
    body: impl FnOnce(&mut ResourceTable, &mut Cx) -> T,
) -> TestResult<T> {
    let widget = app.table(cx);
    let Some(mut table) = widget.borrow_mut::<ResourceTable>() else {
        return Err("the application has no ResourceTable widget".into());
    };
    Ok(body(&mut table, cx))
}

fn selected_key(app: &App, cx: &mut Cx) -> Option<String> {
    app.table(cx)
        .borrow::<ResourceTable>()
        .and_then(|table| table.selected_key())
}

fn snapshot(app: &App, cx: &mut Cx, ids: &[&str], has_more: bool) -> TestResult {
    let total = u64::try_from(ids.len()).map_err(|_| "page length does not fit")?;
    with_table(app, cx, |table, item_cx| {
        table.apply_snapshot(item_cx, Counts::default(), rows(ids), total, has_more, None)
    })
}

fn keys(app: &App, cx: &mut Cx) -> Vec<String> {
    app.table(cx)
        .borrow::<ResourceTable>()
        .map(|table| {
            table
                .loaded_rows()
                .iter()
                .map(|row| row.key.clone())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn given_a_selected_row_when_reselected_then_nothing_changes() -> TestResult {
    let (mut cx, app) = app()?;
    snapshot(&app, &mut cx, &["a", "b", "c"], false)?;
    let picked = with_table(&app, &mut cx, |table, _| {
        table.loaded_rows().get(1).cloned()
    })?
    .ok_or("the table has no second row")?;
    let first = with_table(&app, &mut cx, |table, inner_cx| {
        table.apply_selection_result(inner_cx, picked.clone(), Ok(()))
    })?;
    assert!(first, "picking another row changes the selection");
    assert_eq!(selected_key(&app, &mut cx).as_deref(), Some("key-b"));
    let again = with_table(&app, &mut cx, |table, inner_cx| {
        table.apply_selection_result(inner_cx, picked, Ok(()))
    })?;
    assert!(!again, "re-picking the selected row is not a change");
    assert_eq!(selected_key(&app, &mut cx).as_deref(), Some("key-b"));
    Ok(())
}

#[test]
fn given_a_selected_row_when_cleared_then_it_stays_cleared() -> TestResult {
    let (mut cx, app) = app()?;
    snapshot(&app, &mut cx, &["a", "b"], false)?;
    assert_eq!(selected_key(&app, &mut cx).as_deref(), Some("key-a"));
    assert!(with_table(&app, &mut cx, ResourceTable::clear_selection)?);
    assert_eq!(selected_key(&app, &mut cx), None);
    assert!(!with_table(&app, &mut cx, ResourceTable::clear_selection)?);
    assert_eq!(selected_key(&app, &mut cx), None);
    Ok(())
}

#[test]
fn given_a_selection_when_the_page_is_replaced_then_it_is_kept_only_while_present() -> TestResult {
    let (mut cx, app) = app()?;
    snapshot(&app, &mut cx, &["a", "b", "c"], false)?;
    let third = with_table(&app, &mut cx, |table, _| {
        table.loaded_rows().get(2).cloned()
    })?
    .ok_or("the table has no third row")?;
    assert!(with_table(&app, &mut cx, |table, item_cx| {
        table.apply_selection_result(item_cx, third, Ok(()))
    })?);

    snapshot(&app, &mut cx, &["x", "c", "y"], false)?;
    assert_eq!(selected_key(&app, &mut cx).as_deref(), Some("key-c"));

    snapshot(&app, &mut cx, &["x", "y", "z"], false)?;
    assert_eq!(selected_key(&app, &mut cx).as_deref(), Some("key-x"));
    Ok(())
}

#[test]
fn given_a_new_search_when_its_page_arrives_then_the_exact_match_is_selected() -> TestResult {
    let (mut cx, app) = app()?;
    let mut filter = with_table(&app, &mut cx, |table, _| table.filter())?;
    filter.query = "z".to_owned();
    assert!(with_table(&app, &mut cx, |table, item_cx| {
        table.apply_filter_result(item_cx, filter.clone(), Ok(()))
    })?);
    assert_eq!(
        with_table(&app, &mut cx, |table, _| table.filter())?,
        filter
    );
    snapshot(&app, &mut cx, &["x", "y", "z"], false)?;
    assert_eq!(selected_key(&app, &mut cx).as_deref(), Some("key-z"));
    Ok(())
}

#[test]
fn given_a_failed_filter_result_then_the_current_filter_and_page_stay() -> TestResult {
    let (mut cx, app) = app()?;
    let before = with_table(&app, &mut cx, |table, _| table.filter())?;
    let mut wanted = before.clone();
    wanted.region = Some("eu-west-1".to_owned());
    assert!(!with_table(&app, &mut cx, |table, item_cx| {
        table.apply_filter_result(item_cx, wanted.clone(), Err("database offline".to_owned()))
    })?);
    assert_eq!(
        with_table(&app, &mut cx, |table, _| {
            (table.filter(), table.inventory_error().map(str::to_owned))
        })?,
        (before.clone(), Some("database offline".to_owned()))
    );
    assert!(with_table(&app, &mut cx, |table, item_cx| {
        table.apply_filter_result(item_cx, wanted.clone(), Ok(()))
    })?);
    assert_eq!(
        with_table(&app, &mut cx, |table, _| table.filter())?,
        wanted
    );
    assert_eq!(
        with_table(&app, &mut cx, |table, _| table
            .inventory_error()
            .map(str::to_owned))?,
        None
    );
    Ok(())
}

#[test]
fn given_nothing_selected_when_stepping_then_the_ends_are_reached() -> TestResult {
    let (mut cx, app) = app()?;
    snapshot(&app, &mut cx, &["a", "b", "c"], false)?;
    with_table(&app, &mut cx, |table, item_cx| {
        assert!(table.clear_selection(item_cx));
        let down = table.adjacent_visible_row(1);
        assert_eq!(down.as_ref().map(|(index, _)| *index), Some(0));
        assert_eq!(down.map(|(_, row)| row.key), Some("key-a".to_owned()));
        let up = table.adjacent_visible_row(-1);
        assert_eq!(up.as_ref().map(|(index, _)| *index), Some(2));
        assert_eq!(up.map(|(_, row)| row.key), Some("key-c".to_owned()));
        assert!(table.adjacent_visible_row(0).is_none());
    })?;
    Ok(())
}

#[test]
fn given_the_last_row_selected_when_stepping_then_it_stops_at_the_end() -> TestResult {
    let (mut cx, app) = app()?;
    snapshot(&app, &mut cx, &["a", "b", "c"], false)?;
    let last = with_table(&app, &mut cx, |table, _| {
        table.loaded_rows().get(2).cloned()
    })?
    .ok_or("no third row")?;
    with_table(&app, &mut cx, |table, item_cx| {
        assert!(table.apply_selection_result(item_cx, last, Ok(())));
        table.record_selected_visible_index(2);
        let up = table.adjacent_visible_row(-1);
        assert_eq!(up.as_ref().map(|(index, _)| *index), Some(1));
        assert!(table.adjacent_visible_row(1).is_none());
    })?;
    Ok(())
}

#[test]
fn given_the_first_row_selected_when_stepping_up_then_it_stays_put() -> TestResult {
    let (mut cx, app) = app()?;
    snapshot(&app, &mut cx, &["a", "b"], false)?;
    assert_eq!(
        with_table(&app, &mut cx, |table, _| {
            table
                .adjacent_visible_row(-1)
                .map(|(index, row)| (index, row.key))
        })?,
        None
    );
    assert_eq!(
        with_table(&app, &mut cx, |table, _| {
            table
                .adjacent_visible_row(1)
                .map(|(index, row)| (index, row.key))
        })?,
        Some((1, "key-b".to_owned()))
    );
    assert_eq!(selected_key(&app, &mut cx).as_deref(), Some("key-a"));
    Ok(())
}

#[test]
fn given_a_stale_selection_index_when_stepping_then_the_row_is_found_by_key() -> TestResult {
    let (mut cx, app) = app()?;
    snapshot(&app, &mut cx, &["a", "b", "c"], false)?;
    with_table(&app, &mut cx, |table, _| {
        table.record_selected_visible_index(2);
        assert_eq!(
            table
                .adjacent_visible_row(1)
                .map(|(index, row)| (index, row.key)),
            Some((1, "key-b".to_owned())),
            "the selected key sits at row 0, so down from it is row 1"
        );
    })?;
    Ok(())
}

#[test]
fn given_an_empty_table_when_stepping_then_nothing_is_offered() -> TestResult {
    let (mut cx, app) = app()?;
    with_table(&app, &mut cx, |table, item_cx| {
        table.apply_snapshot(item_cx, Counts::default(), Vec::new(), 0, false, None);
        assert!(table.selected_row().is_none());
        assert!(table.adjacent_visible_row(1).is_none());
        assert!(table.adjacent_visible_row(-1).is_none());
    })?;
    Ok(())
}

#[test]
fn given_a_failed_snapshot_then_the_page_is_emptied_and_the_error_is_shown() -> TestResult {
    let (mut cx, app) = app()?;
    snapshot(&app, &mut cx, &["a", "b"], true)?;
    with_table(&app, &mut cx, |table, item_cx| {
        table.apply_snapshot(
            item_cx,
            Counts::default(),
            rows(&["a", "b"]),
            2,
            true,
            Some("connection refused".to_owned()),
        );
        assert_eq!(table.visible_len(), 0);
        assert!(table.selected_row().is_none());
        assert_eq!(table.inventory_error(), Some("connection refused"));
    })?;
    snapshot(&app, &mut cx, &["a"], false)?;
    assert_eq!(
        with_table(&app, &mut cx, |table, _| table
            .inventory_error()
            .map(str::to_owned))?,
        None
    );
    Ok(())
}

#[test]
fn given_a_page_with_more_when_more_succeeds_then_it_is_appended() -> TestResult {
    let (mut cx, app) = app()?;
    snapshot(&app, &mut cx, &["a", "b"], true)?;
    let filter = with_table(&app, &mut cx, |table, _| table.begin_more())?
        .ok_or("a page that has more should offer a next-page request")?;
    assert!(with_table(&app, &mut cx, |table, _| table.begin_more())?.is_none());
    assert!(with_table(&app, &mut cx, |table, item_cx| {
        table.apply_more(item_cx, &filter, rows(&["c"]), false, None)
    })?);
    assert_eq!(keys(&app, &mut cx), Vec::from(["key-a", "key-b", "key-c"]));
    assert!(with_table(&app, &mut cx, |table, _| table.begin_more())?.is_none());
    Ok(())
}

#[test]
fn given_a_next_page_failure_then_the_loaded_rows_stay_and_the_error_is_shown() -> TestResult {
    let (mut cx, app) = app()?;
    snapshot(&app, &mut cx, &["a", "b"], true)?;
    let filter = with_table(&app, &mut cx, |table, _| table.begin_more())?
        .ok_or("a page that has more should offer a next-page request")?;
    assert!(with_table(&app, &mut cx, |table, item_cx| {
        table.apply_more(
            item_cx,
            &filter,
            Vec::new(),
            true,
            Some("timeout".to_owned()),
        )
    })?);
    assert_eq!(
        with_table(&app, &mut cx, |table, _| table.visible_len())?,
        2
    );
    let error = with_table(&app, &mut cx, |table, _| {
        table.inventory_error().map(str::to_owned)
    })?;
    assert!(
        error.as_deref().is_some_and(|e| e.contains("timeout")),
        "error: {error:?}"
    );
    Ok(())
}

#[test]
fn given_an_unrequested_or_stale_next_page_then_it_is_ignored() -> TestResult {
    let (mut cx, app) = app()?;
    snapshot(&app, &mut cx, &["a"], true)?;
    assert!(!with_table(&app, &mut cx, |table, item_cx| {
        table.apply_more(item_cx, &Filter::default(), rows(&["x"]), false, None)
    })?);
    assert_eq!(
        with_table(&app, &mut cx, |table, _| table.visible_len())?,
        1
    );

    let filter = with_table(&app, &mut cx, |table, _| table.begin_more())?
        .ok_or("a page that has more should offer a next-page request")?;
    let mut stale = filter.clone();
    stale.query = "old search".to_owned();
    assert!(!with_table(&app, &mut cx, |table, item_cx| {
        table.apply_more(item_cx, &stale, rows(&["x"]), false, None)
    })?);
    assert_eq!(
        with_table(&app, &mut cx, |table, _| table.visible_len())?,
        1
    );
    assert!(with_table(&app, &mut cx, |table, item_cx| {
        table.apply_more(item_cx, &filter, rows(&["b"]), false, None)
    })?);
    assert_eq!(
        with_table(&app, &mut cx, |table, _| table.visible_len())?,
        2
    );
    Ok(())
}

#[test]
fn given_loaded_rows_when_reading_facets_then_options_are_ranked_and_counted() -> TestResult {
    let (mut cx, app) = app()?;
    let mut page = Vec::new();
    page.push(row("a", "AWS::EC2::Instance"));
    page.push(row("b", "AWS::EC2::Instance"));
    page.push(row("c", "AWS::S3::Bucket"));
    page.push(row("d", "AWS::EC2::Instance"));
    page.push(row("e", "AWS::Lambda::Function"));
    let total = u64::try_from(page.len()).map_err(|_| "page length does not fit")?;
    with_table(&app, &mut cx, |table, item_cx| {
        table.apply_snapshot(item_cx, Counts::default(), page, total, true, None)
    })?;
    assert_eq!(
        with_table(&app, &mut cx, |table, _| table.options(Facet::Kind))?,
        Vec::from([
            "AWS::EC2::Instance",
            "AWS::S3::Bucket",
            "AWS::Lambda::Function"
        ])
    );
    assert_eq!(
        with_table(&app, &mut cx, |table, _| {
            table.facet_count(Facet::Kind, "AWS::EC2::Instance")
        })?,
        Some(3)
    );
    assert_eq!(
        with_table(&app, &mut cx, |table, _| {
            table.facet_count(Facet::Account, "111111111111")
        })?,
        Some(5)
    );
    assert_eq!(
        with_table(&app, &mut cx, |table, _| {
            table.facet_count(Facet::Kind, "AWS::DynamoDB::Table")
        })?,
        None
    );

    let filter = with_table(&app, &mut cx, |table, _| table.begin_more())?
        .ok_or("a page that has more should offer a next-page request")?;
    let mut next = Vec::new();
    next.push(row("f", "AWS::S3::Bucket"));
    next.push(row("g", "AWS::S3::Bucket"));
    next.push(row("h", "AWS::S3::Bucket"));
    assert!(with_table(&app, &mut cx, |table, item_cx| {
        table.apply_more(item_cx, &filter, next, false, None)
    })?);
    assert_eq!(
        with_table(&app, &mut cx, |table, _| {
            table.facet_count(Facet::Kind, "AWS::S3::Bucket")
        })?,
        Some(4)
    );
    assert_eq!(
        with_table(&app, &mut cx, |table, _| table.options(Facet::Kind))?,
        Vec::from([
            "AWS::S3::Bucket",
            "AWS::EC2::Instance",
            "AWS::Lambda::Function"
        ]),
        "an appended page is re-ranked: buckets now outnumber instances"
    );
    Ok(())
}

const HOUR_MS: i64 = 3_600_000;
const SIXTY_DAYS_MS: i64 = 60 * 24 * HOUR_MS;

fn changed_row(id: &str, age_ms: Option<i64>) -> Row {
    let mut row = row(id, "AWS::EC2::VPC");
    row.last_changed_ms = age_ms.map(|age| now_ms().saturating_sub(age));
    row
}

fn three_changes() -> Vec<Row> {
    vec![
        changed_row("fresh", Some(HOUR_MS)),
        changed_row("old", Some(SIXTY_DAYS_MS)),
        changed_row("never", None),
    ]
}

fn snapshot_rows(app: &App, cx: &mut Cx, rows: Vec<Row>) -> TestResult {
    let total = u64::try_from(rows.len()).map_err(|_| "row count does not fit")?;
    with_table(app, cx, |table, item_cx| {
        table.apply_snapshot(item_cx, Counts::default(), rows, total, false, None)
    })
}

fn set_window(app: &App, cx: &mut Cx, window: ChangedWithin) -> TestResult {
    with_table(app, cx, |table, item_cx| {
        table.set_changed_within(item_cx, window)
    })
}

#[test]
fn given_a_changed_window_when_the_table_is_exported_then_the_copy_counts_the_rows_shown()
-> TestResult {
    let (mut cx, mut app) = app()?;
    snapshot_rows(&app, &mut cx, three_changes())?;
    set_window(&app, &mut cx, ChangedWithin::Day)?;
    app.export_table_csv(&mut cx);
    let status = with_table(&app, &mut cx, |table, _| table.status_line())?;
    assert_eq!(status, "Copied 1 row as CSV");

    set_window(&app, &mut cx, ChangedWithin::Any)?;
    app.export_table_csv(&mut cx);
    let resolved_status = with_table(&app, &mut cx, |table, _| table.status_line())?;
    assert_eq!(resolved_status, "Copied 3 rows as CSV");
    Ok(())
}

#[test]
fn missing_catalog_is_not_a_zero_change_count_or_an_exportable_inventory() -> TestResult {
    let (mut cx, app) = app()?;
    set_window(&app, &mut cx, ChangedWithin::Day)?;
    snapshot_rows(&app, &mut cx, Vec::new())?;
    with_table(&app, &mut cx, |table, item_cx| {
        table.apply_estate(
            item_cx,
            crate::data::Estate::default(),
            Some("Catalog missing".into()),
        );
        assert_eq!(table.status_line(), "Catalog missing");
        assert!(!table.can_drill());
        assert_eq!(
            table.export_blocked().as_deref(),
            Some("Nothing copied · Catalog missing")
        );
    })?;
    snapshot_rows(&app, &mut cx, three_changes())?;
    with_table(&app, &mut cx, |table, item_cx| {
        let estate = crate::data::Estate {
            nodes: three_changes().into(),
            ..Default::default()
        };
        table.apply_estate(item_cx, estate, Some("Relationships unavailable".into()));
        assert!(
            table
                .status_line()
                .ends_with("1 changed in the last 24 hours")
        );
        assert!(table.can_drill());
        assert_eq!(table.export_blocked(), None);
    })?;
    Ok(())
}

#[test]
fn changed_window_status_distinguishes_unavailable_empty_and_recovered_data() -> TestResult {
    let (mut cx, app) = app()?;
    set_window(&app, &mut cx, ChangedWithin::Day)?;
    snapshot_rows(&app, &mut cx, Vec::new())?;
    let status = with_table(&app, &mut cx, |table, _| table.status_line())?;
    assert!(
        status.ends_with("0 changed in the last 24 hours"),
        "{status}"
    );

    with_table(&app, &mut cx, |table, item_cx| {
        table.apply_snapshot(
            item_cx,
            Counts::default(),
            three_changes(),
            3,
            false,
            Some("connection refused".to_owned()),
        );
        assert_eq!(table.visible_len(), 0);
        assert_eq!(table.changed_within(), ChangedWithin::Day);
        let next_status = table.status_line();
        assert!(
            next_status.contains("Database error · connection refused"),
            "{next_status}"
        );
        assert!(
            !next_status.contains("changed in the last"),
            "{next_status}"
        );
    })?;

    snapshot_rows(&app, &mut cx, three_changes())?;
    let resolved_status = with_table(&app, &mut cx, |table, _| table.status_line())?;
    assert!(
        resolved_status.ends_with("1 changed in the last 24 hours"),
        "{resolved_status}"
    );

    with_table(&app, &mut cx, |table, item_cx| {
        table.apply_portable_error(item_cx, "refresh failed".to_owned(), true);
        assert_eq!(table.visible_len(), 1);
        assert_eq!(table.changed_within(), ChangedWithin::Day);
        let next_status = table.status_line();
        assert!(
            next_status.contains("Database error · refresh failed"),
            "{next_status}"
        );
        assert!(
            !next_status.contains("changed in the last"),
            "{next_status}"
        );
    })?;
    Ok(())
}

#[test]
fn given_a_changed_window_when_facet_counts_are_read_then_they_count_only_the_rows_shown()
-> TestResult {
    let (mut cx, app) = app()?;
    snapshot_rows(&app, &mut cx, three_changes())?;
    let kind = "AWS::EC2::VPC";
    let count = |next_cx: &mut Cx| {
        with_table(&app, next_cx, |table, _| {
            table.facet_count(Facet::Kind, kind)
        })
    };
    assert_eq!(count(&mut cx)?, Some(3));
    set_window(&app, &mut cx, ChangedWithin::Day)?;
    assert_eq!(count(&mut cx)?, Some(1));
    Ok(())
}

#[test]
fn given_a_changed_window_when_a_view_is_saved_then_the_file_has_no_trace_of_it_and_applying_it_keeps_the_window()
-> TestResult {
    let (mut cx, mut app) = app()?;
    snapshot_rows(&app, &mut cx, three_changes())?;
    set_window(&app, &mut cx, ChangedWithin::Day)?;
    let filter = Filter {
        kind: Some("AWS::EC2::VPC".into()),
        ..Filter::default()
    };
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("views.tsv");
    let mut workspace = Workspace::default();
    workspace.views.push(SavedView {
        name: "vpcs".into(),
        filter: filter.clone(),
    });
    workspace.persist_to(&path)?;
    let text = std::fs::read_to_string(&path)?;
    assert!(
        text.contains("view\tvpcs\t"),
        "the view was not written: {text}"
    );
    for trace in ["changed", "Day", "Week", "Month"] {
        assert!(!text.contains(trace), "saved view mentions {trace}: {text}");
    }
    with_gated_worker(&mut app, |item_app| {
        item_app.open_inventory_filter(&mut cx, filter.clone());
    });
    let window = with_table(&app, &mut cx, |table, _| table.changed_within())?;
    assert_eq!(window, ChangedWithin::Day);
    Ok(())
}

#[test]
fn given_a_changed_window_when_a_page_lands_with_a_hidden_first_row_then_a_shown_row_is_selected()
-> TestResult {
    let (mut cx, app) = app()?;
    set_window(&app, &mut cx, ChangedWithin::Day)?;
    snapshot_rows(
        &app,
        &mut cx,
        vec![
            changed_row("old", Some(SIXTY_DAYS_MS)),
            changed_row("fresh", Some(HOUR_MS)),
        ],
    )?;
    match selected_key(&app, &mut cx).as_deref() {
        Some("key-fresh") => Ok(()),
        other => Err(format!("the selection sits on {other:?}, not the shown row").into()),
    }
}

#[test]
fn given_a_table_still_loading_when_it_is_exported_then_nothing_is_copied() -> TestResult {
    let (mut cx, mut app) = app()?;
    snapshot(&app, &mut cx, &["stale"], false)?;
    with_table(&app, &mut cx, |table, _| table.set_loading(true))?;
    app.export_table_csv(&mut cx);
    let status = with_table(&app, &mut cx, |table, _| table.status_line())?;
    assert_eq!(status, "Nothing copied · inventory is still loading");

    snapshot(&app, &mut cx, &["first"], true)?;
    app.export_table_csv(&mut cx);
    let resolved_status = with_table(&app, &mut cx, |table, _| table.status_line())?;
    assert_eq!(
        resolved_status,
        "Nothing copied · inventory is still loading"
    );

    snapshot(&app, &mut cx, &["first", "second"], false)?;
    app.export_table_csv(&mut cx);
    let resolved_status = with_table(&app, &mut cx, |table, _| table.status_line())?;
    assert_eq!(resolved_status, "Copied 2 rows as CSV");
    Ok(())
}

#[test]
fn given_a_failed_next_page_when_the_table_is_exported_then_the_failure_is_reported() -> TestResult
{
    let (mut cx, mut app) = app()?;
    snapshot(&app, &mut cx, &["first"], true)?;
    with_table(&app, &mut cx, |table, item_cx| {
        let filter = table.begin_more().ok_or("no next page")?;
        table.apply_more(
            item_cx,
            &filter,
            Vec::new(),
            false,
            Some("page lost".to_owned()),
        );
        Ok::<_, &str>(())
    })??;
    app.export_table_csv(&mut cx);
    let status = with_table(&app, &mut cx, |table, _| table.status_line())?;
    assert!(status.starts_with("Nothing copied · "), "{status}");
    assert!(status.contains("page lost"), "{status}");
    Ok(())
}
