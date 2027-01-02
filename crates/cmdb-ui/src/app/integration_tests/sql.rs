use super::*;
use inventory_harness::postgres::{admin_url, url_with_credentials};
use sqlx::{Connection, PgConnection};

const POLL_ATTEMPTS: usize = 1_000;

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn inventory_sql_panel_checks_reader_role_bounds_results_and_clears_stale_output() -> TestResult {
    supervised(|| {
        let rt = runtime()?;
        let mut admin = rt.block_on(PgConnection::connect(&admin_url()?))?;
        let role: String = rt.block_on(
            sqlx::query_scalar(
                "SELECT 'cmdb_ui_reader_' || replace(gen_random_uuid()::text, '-', '')",
            )
            .fetch_one(&mut admin),
        )?;
        let fixture = rt.block_on(Fixture::new())?;
        let case = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            rt.block_on(panel_case(&fixture, &role))
        }));
        let deleted = rt.block_on(fixture.finish());
        let dropped = rt.block_on(
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "DROP ROLE IF EXISTS \"{role}\""
            )))
            .execute(&mut admin),
        );
        deleted?;
        dropped?;
        match case {
            Ok(result) => result,
            Err(cause) => std::panic::resume_unwind(cause),
        }
    })
}

async fn panel_case(fixture: &Fixture, role: &str) -> TestResult {
    let mut owner = PgConnection::connect(fixture.url()).await?;
    let reader_url = create_reader_url(&mut owner, fixture.url(), role).await?;
    let (mut cx, mut app) = app()?;
    app.worker_config = Some(WorkerConfig {
        database: Some(reader_url.clone()),
        ..WorkerConfig::default()
    });
    click(&mut app, &mut cx, ids!(sql_toggle));
    assert!(app.ui.view(&mut cx, ids!(sql_panel)).visible());
    assert!(!app.ui.view(&mut cx, ids!(table_pane)).visible());

    text_action(&mut app, &mut cx, ids!(sql_input), "SELECT 42 AS answer");
    click(&mut app, &mut cx, ids!(sql_run));
    wait_for_condition(&mut app, &mut cx, |item_app, item_cx| {
        item_app
            .ui
            .label(item_cx, ids!(sql_status))
            .text()
            .contains("Read complete")
    })?;
    assert!(
        app.ui
            .label(&mut cx, ids!(sql_results))
            .text()
            .contains("answer")
    );
    assert!(
        app.ui
            .label(&mut cx, ids!(sql_results))
            .text()
            .contains("42")
    );

    text_action(
        &mut app,
        &mut cx,
        ids!(sql_input),
        "DELETE FROM inventory.resources",
    );
    click(&mut app, &mut cx, ids!(sql_run));
    wait_for_condition(&mut app, &mut cx, |item_app, item_cx| {
        item_app
            .ui
            .label(item_cx, ids!(sql_status))
            .text()
            .contains("SQL denied")
    })?;
    assert!(app.ui.label(&mut cx, ids!(sql_results)).text().is_empty());

    text_action(&mut app, &mut cx, ids!(sql_input), "SELECT 42 AS answer");
    click(&mut app, &mut cx, ids!(sql_run));
    wait_for_condition(&mut app, &mut cx, |item_app, item_cx| {
        item_app
            .ui
            .label(item_cx, ids!(sql_status))
            .text()
            .contains("Read complete")
    })?;
    text_action(
        &mut app,
        &mut cx,
        ids!(sql_input),
        "SELECT 1 AS empty WHERE false",
    );
    click(&mut app, &mut cx, ids!(sql_run));
    wait_for_condition(&mut app, &mut cx, |item_app, item_cx| {
        item_app
            .ui
            .label(item_cx, ids!(sql_status))
            .text()
            .contains("Read complete")
    })?;
    assert_eq!(
        app.ui.label(&mut cx, ids!(sql_results)).text(),
        "No rows returned"
    );

    text_action(
        &mut app,
        &mut cx,
        ids!(sql_input),
        "SELECT generate_series(1, 200) AS value",
    );
    click(&mut app, &mut cx, ids!(sql_run));
    wait_for_condition(&mut app, &mut cx, |item_app, item_cx| {
        item_app
            .ui
            .label(item_cx, ids!(sql_status))
            .text()
            .contains("Read complete")
    })?;
    let bounded = app.ui.label(&mut cx, ids!(sql_results)).text();
    assert!(bounded.contains("200 rows"));
    assert!(bounded.contains("showing at most 24 rows and 12 columns"));
    assert!(!bounded.lines().any(|line| line == "200"));
    app.start_worker_with_config(&mut cx, WorkerConfig::default());
    assert!(app.ui.label(&mut cx, ids!(sql_results)).text().is_empty());
    assert!(
        app.ui
            .label(&mut cx, ids!(sql_status))
            .text()
            .contains("discarded")
    );
    app.worker_config = Some(WorkerConfig {
        database: Some(reader_url.clone()),
        ..WorkerConfig::default()
    });

    text_action(&mut app, &mut cx, ids!(sql_input), "  ");
    click(&mut app, &mut cx, ids!(sql_run));
    assert_eq!(
        app.ui.label(&mut cx, ids!(sql_status)).text(),
        "Enter a read-only query"
    );
    assert!(app.ui.label(&mut cx, ids!(sql_results)).text().is_empty());

    app.worker_config = Some(WorkerConfig {
        database: Some(fixture.url().to_owned()),
        ..WorkerConfig::default()
    });
    text_action(&mut app, &mut cx, ids!(sql_input), "SELECT 42 AS answer");
    click(&mut app, &mut cx, ids!(sql_run));
    wait_for_condition(&mut app, &mut cx, |item_app, item_cx| {
        item_app
            .ui
            .label(item_cx, ids!(sql_status))
            .text()
            .contains("reader role")
    })?;
    assert!(app.ui.label(&mut cx, ids!(sql_results)).text().is_empty());

    app.worker_config = Some(WorkerConfig {
        database: Some(reader_url),
        ..WorkerConfig::default()
    });
    text_action(
        &mut app,
        &mut cx,
        ids!(sql_input),
        "SELECT pg_sleep(60)::text",
    );
    click(&mut app, &mut cx, ids!(sql_run));
    let pid = tokio::time::timeout(Duration::from_secs(2), async {
        for _ in 0..POLL_ATTEMPTS {
            let active: Option<i32> = sqlx::query_scalar(
                "SELECT pid FROM pg_stat_activity WHERE datname=current_database() \
                         AND usename=$1 AND state='active' AND query LIKE 'SELECT pg_sleep%'",
            )
            .bind(role)
            .fetch_optional(&mut owner)
            .await?;
            if let Some(pid) = active {
                return TestResult::Ok(pid);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        Err("reader query never became active".into())
    })
    .await??;
    app.start_worker_with_config(&mut cx, WorkerConfig::default());
    assert_eq!(
        app.ui.label(&mut cx, ids!(sql_status)).text(),
        "Database changed · previous query discarded"
    );
    wait_for_condition(&mut app, &mut cx, |item_app, _| {
        item_app.sql_action.is_idle()
    })?;
    let stopped: bool =
        sqlx::query_scalar("SELECT NOT EXISTS (SELECT FROM pg_stat_activity WHERE pid=$1)")
            .bind(pid)
            .fetch_one(&mut owner)
            .await?;
    assert!(
        stopped,
        "SQL reader returned while its backend was still active"
    );
    assert!(app.ui.label(&mut cx, ids!(sql_results)).text().is_empty());
    click(&mut app, &mut cx, ids!(sql_toggle));
    assert!(!app.ui.view(&mut cx, ids!(sql_panel)).visible());
    assert!(app.ui.view(&mut cx, ids!(table_pane)).visible());
    shutdown(&mut app, &mut cx);
    owner.close().await?;
    Ok(())
}

fn click(app: &mut App, cx: &mut Cx, path: &[LiveId]) {
    let button = app.ui.button(cx, path);
    let actions = cx.capture_actions(|inner_cx| {
        inner_cx.widget_action(
            button.widget_uid(),
            ButtonAction::Clicked(Default::default()),
        )
    });
    app.handle_event(cx, &Event::Actions(actions));
}

async fn create_reader_url(
    owner: &mut PgConnection,
    owner_url: &str,
    role: &str,
) -> TestResult<String> {
    let password: String = sqlx::query_scalar("SELECT gen_random_uuid()::text")
        .fetch_one(&mut *owner)
        .await?;
    let mut tx = owner.begin().await?;
    for ddl in [
        format!(
            "CREATE ROLE \"{role}\" LOGIN PASSWORD '{password}' NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS"
        ),
        format!("GRANT USAGE ON SCHEMA inventory TO \"{role}\""),
        format!("GRANT SELECT ON ALL TABLES IN SCHEMA inventory TO \"{role}\""),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(ddl))
            .execute(&mut *tx)
            .await?;
    }
    let url = url_with_credentials(owner_url, role, &password)?;
    tx.commit().await?;
    Ok(url)
}
