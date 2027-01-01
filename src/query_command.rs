use crate::cli::QueryCommand;
use inventory_assessment::query::{
    library::{InventoryLibrary, inventory_snapshot_schema},
    q03, q08,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_read::native::{NativeReadOptions, NativeReader};
use std::{process::ExitCode, time::Duration};
use tokio_util::sync::CancellationToken;

pub(crate) mod capture;
pub(crate) mod decision;
mod dispatch;
pub(crate) mod library_run;
mod render;
pub(crate) mod select;

use decision::Reason;
pub(crate) use dispatch::library_query;
use library_run::LibraryAnswer;
use select::{LibraryRequest, Target};

pub(super) async fn execute(command: QueryCommand) -> anyhow::Result<(String, ExitCode)> {
    let cancel = CancellationToken::new();
    crate::signal_watcher::supervise(&cancel, execute_with_cancel(command, &cancel)).await
}

async fn execute_with_cancel(
    command: QueryCommand,
    cancel: &CancellationToken,
) -> anyhow::Result<(String, ExitCode)> {
    let local = q08::LocalQueryCatalog::bundled()?;
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    let bundled = local.query_catalog();
    let directory = dispatch::build_directory(&bundled, &library);
    match command {
        QueryCommand::List => {
            render::render_list(&local, &library, &schema).map_err(anyhow::Error::from)
        }
        QueryCommand::Show { query: selector } => {
            dispatch::render_show(&selector, &local, &library, &schema, &directory)
        }
        QueryCommand::Execute {
            query: selector,
            database_env,
            account,
            region,
        } => match dispatch::resolve_cli_selector(&selector, &directory)? {
            Target::Bundled(_) => {
                let query = local
                    .resolve_selector(&selector)
                    .map_err(render::LocalQueryCliError::from)?;
                let outcome = local
                    .execute(query.id(), dispatch::offline_budget(), cancel)
                    .await
                    .map_err(render::LocalQueryCliError::from)?;
                render::render_outcome(&query, outcome).map_err(anyhow::Error::from)
            }
            Target::Library(subject, question) => {
                let raw_url = database_env
                    .as_deref()
                    .and_then(|name| std::env::var(name).ok());
                let (request, url) = match dispatch::prepare_library_cli_request(
                    subject,
                    question,
                    raw_url,
                    account.as_deref(),
                    region.as_deref(),
                ) {
                    Ok(prepared) => prepared,
                    Err(reason) => return Ok(refused(reason)),
                };
                let catalog = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())?;
                let answer = execute_library(
                    &catalog,
                    &request,
                    &url,
                    CLI_READ_OPTIONS,
                    q03::QueryBudget::default(),
                    cancel,
                )
                .await?;
                match answer {
                    Ok(resolved_answer) => {
                        let query = library_query(&library, &schema, subject, question)?;
                        render::render_library_answer(&query, &resolved_answer, &request)
                            .map_err(anyhow::Error::from)
                    }
                    Err(reason) => Ok(refused(reason)),
                }
            }
        },
    }
}

fn refused(reason: Reason) -> (String, ExitCode) {
    eprintln!("{}", render::refusal_message(reason));
    (String::new(), ExitCode::from(render::REFUSED))
}

const CLI_READ_OPTIONS: NativeReadOptions = NativeReadOptions {
    max_connections: 1,
    acquire_timeout: Duration::from_secs(5),
    statement_timeout: Duration::from_secs(30),
    max_snapshot_age: Duration::from_secs(60),
};

pub(crate) async fn execute_library(
    catalog: &RuntimeCatalog<'_>,
    request: &LibraryRequest,
    url: &str,
    options: NativeReadOptions,
    budget: q03::QueryBudget,
    cancel: &CancellationToken,
) -> anyhow::Result<Result<LibraryAnswer, Reason>> {
    let plan = match dispatch::prepare_library_execution(catalog, request.subject)? {
        Ok(plan) => plan,
        Err(reason) => return Ok(Err(reason)),
    };
    let reader = match NativeReader::open(url, options).await {
        Ok(reader) => reader,
        Err(error) => {
            warn_database("open", &error);
            return Ok(Err(Reason::DbUnavailable));
        }
    };
    let read = read_capture(&reader, catalog, request, &plan, cancel).await;
    reader.close().await;
    let (contract, observed, resources) = match read? {
        Ok(resolved_read) => resolved_read,
        Err(reason) => return Ok(Err(reason)),
    };
    let capture = match capture::build_capture(
        contract,
        &plan.registration,
        &plan.kind,
        observed,
        resources,
    ) {
        Ok(capture) => capture,
        Err(reason) => return Ok(Err(reason)),
    };
    Ok(library_run::run_library(
        &capture,
        request.subject,
        request.question,
        request.account.as_ref(),
        request.region.as_ref(),
        budget,
        cancel,
    )
    .await)
}

type Read = (
    inventory_read::native::NativeReadContract,
    Vec<inventory_assessment::query::library::projection::CapturedScope>,
    Vec<(
        inventory_core::inventory::ResourceKey,
        inventory_core::record::Record,
    )>,
);

fn sql_error_category(sql: &sqlx::Error) -> &'static str {
    if let sqlx::Error::Tls(_) = sql {
        "tls"
    } else if let sqlx::Error::PoolTimedOut = sql {
        "timeout"
    } else if let sqlx::Error::Io(_) = sql {
        "io"
    } else if let sqlx::Error::Database(db) = sql
        && db.code().is_some_and(|code| code.starts_with("28"))
    {
        "authentication"
    } else {
        "postgres"
    }
}

fn warn_database(stage: &str, error: &inventory_read::native::NativeReadError) {
    use inventory_read::native::NativeReadError;
    let category = match error {
        NativeReadError::Sql(sql) | NativeReadError::View(inventory_read::StoreError::Sql(sql)) => {
            sql_error_category(sql)
        }
        NativeReadError::Options
        | NativeReadError::Backend
        | NativeReadError::Filter
        | NativeReadError::PageBudget
        | NativeReadError::ResourceBudget
        | NativeReadError::SnapshotExpired
        | NativeReadError::Contract
        | NativeReadError::View(_) => "reader",
    };
    tracing::warn!(stage, category, "database read failed");
}

async fn read_capture(
    reader: &NativeReader,
    catalog: &RuntimeCatalog<'_>,
    request: &LibraryRequest,
    plan: &dispatch::LibraryExecutionPlan,
    cancel: &CancellationToken,
) -> anyhow::Result<Result<Read, Reason>> {
    let mut snapshot = match reader.snapshot().await {
        Ok(snapshot) => snapshot,
        Err(error) => {
            warn_database("snapshot", &error);
            return Ok(Err(Reason::DbUnavailable));
        }
    };
    let capture_result = cancel
        .run_until_cancelled(async {
            if !capture::catalog_matches(snapshot.contract(), catalog) {
                return Ok(Err(Reason::CatalogMismatch));
            }
            let rows = match plan.operations.as_deref() {
                None => Vec::new(),
                Some(operations) => match capture::read_scopes(
                    &mut snapshot,
                    operations,
                    request.account.as_ref(),
                    request.region.as_ref(),
                )
                .await
                {
                    Ok(Ok(rows)) => rows,
                    Ok(Err(reason)) => return Ok(Err(reason)),
                    Err(error) => return dispatch::classify_read_error(error),
                },
            };
            let observed = capture::captured_coverage(&rows, &plan.planned, &plan.kind);
            if let Some(reason) = capture::early_gate(&observed) {
                return Ok(Err(reason));
            }
            let resources = match capture::read_resources(
                &mut snapshot,
                &plan.kind,
                request.account.as_ref(),
                request.region.as_ref(),
            )
            .await
            {
                Ok(Ok(resources)) => resources,
                Ok(Err(reason)) => return Ok(Err(reason)),
                Err(error) => return dispatch::classify_read_error(error),
            };
            let contract = snapshot.contract().clone();
            Ok(Ok((contract, observed, resources)))
        })
        .await;
    let finished = snapshot.finish().await;
    let result =
        capture_result.ok_or_else(|| anyhow::anyhow!(crate::signal_watcher::INTERRUPTED))?;
    if let Err(error) = finished {
        if matches!(result, Ok(Ok(_))) {
            return dispatch::classify_read_error(error);
        }
        warn_database("finish", &error);
    }
    result
}
